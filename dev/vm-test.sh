#!/usr/bin/env bash
# Two things that need a machine of their own, so this starts a small one:
#
# - tidy and undo on real FAT32, exFAT and NTFS drives;
# - cut the power during a run, start again, and check every file.
#
# Needs Linux, Podman, KVM, and mkfs for the three kinds of drive. Nothing is
# installed or mounted on your computer. Takes about a minute.
#
#   dev/vm-test.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
work="$(mktemp -d)"
box="tori-vm-$$"
trap 'podman rm -f -t 0 "$box" > /dev/null 2>&1 || true; rm -rf "$work"' EXIT

cargo build -q -p tori-cli -p tori-fixtures
it="$(cargo test -p tori-core --test it --no-run 2>&1 | sed -n 's/.*Executable[^(]*(\(.*\))/\1/p')"

mkdir -p "$work"/root/{bin,lib64,mods,dev,proc,tmp,mnt,root}
cp dev/vm/cut.sh "$work/"
install -m 755 dev/vm/init "$work/root/init"
cp target/debug/tori-cli target/debug/tori-fixtures "$work/root/bin/"
cp "$it" "$work/root/bin/it"
for program in "$work"/root/bin/*; do
  ldd "$program" | grep -o '/[^ ]*' | xargs -I{} cp -Lf {} "$work/root/lib64/"
done
kernel="/lib/modules/$(uname -r)"
cp "$kernel/vmlinuz" "$work/"
for module in fat/fat fat/vfat exfat/exfat ntfs3/ntfs3; do
  xz -dc "$kernel/kernel/fs/$module.ko.xz" > "$work/root/mods/${module#*/}.ko"
done
truncate -s 300M "$work"/{fat32,exfat,ntfs}.img
mkfs.vfat -F 32 "$work/fat32.img" > /dev/null
mkfs.exfat "$work/exfat.img" > /dev/null
mkfs.ntfs -Q -F "$work/ntfs.img" > /dev/null 2>&1

podman run -d --name "$box" --device /dev/kvm -v "$work:/vm:z" registry.fedoraproject.org/fedora:44 sleep 900 > /dev/null
podman exec "$box" dnf -y -q install qemu-system-x86-core busybox cpio e2fsprogs > /dev/null 2>&1
podman exec -w /vm/root "$box" sh -c '
  cp "$(command -v busybox)" bin/
  ldd bin/busybox 2> /dev/null | grep -o "/[^ ]*" | xargs -I{} cp -Lf {} lib64/
  for tool in $(busybox --list); do [ -e "bin/$tool" ] || ln -s busybox "bin/$tool"; done
  find . | cpio -o -H newc --quiet > ../initrd'

echo "Drives:"
drives="$(podman exec -w /vm "$box" timeout 60 qemu-system-x86_64 -enable-kvm -cpu host -m 1500 -smp 2 \
  -nographic -no-reboot -kernel vmlinuz -initrd initrd -append 'console=ttyS0 quiet rdinit=/init phase=drives' \
  -drive file=fat32.img,if=virtio,format=raw -drive file=exfat.img,if=virtio,format=raw \
  -drive file=ntfs.img,if=virtio,format=raw < /dev/null | grep -aoE 'drive [a-z0-9]+|test result: .*filtered out' || true)"
echo "$drives"
[ "$(grep -c 'result: ok. 1 passed' <<< "$drives")" = 3 ]

echo "Power cuts:"
podman exec -w /vm "$box" sh -c 'seq 40 40 960 | xargs -P 4 -n 1 bash cut.sh'
