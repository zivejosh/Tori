#!/usr/bin/env bash
# Cut the machine's power some milliseconds into a run, start it again, and
# check every file. Runs inside the container that dev/vm-test.sh starts.
#
#   cut.sh <milliseconds>
set -uo pipefail
cd /vm
disk=/tmp/disk$1.img said=/tmp/said$1 found=/tmp/found$1
truncate -s 400M "$disk" && mkfs.ext4 -q -F "$disk"
boot() {
  exec qemu-system-x86_64 -enable-kvm -cpu host -m 700 -smp 2 -nographic -no-reboot \
    -kernel vmlinuz -initrd initrd -append "console=ttyS0 quiet rdinit=/init phase=$1" \
    -drive "file=$disk,if=virtio,format=raw,cache=writeback" < /dev/null
}
(boot run) > "$said" 2>&1 & machine=$!
for _ in $(seq 400); do grep -aq STARTED "$said" && break; sleep 0.05; done
grep -aq STARTED "$said" || { echo "cut at $1 ms: the machine never got going"; exit 1; }
sleep "$(printf '0.%03d' "$1")"
# Whatever the machine had not synced is gone now.
kill -9 $machine; wait $machine 2> /dev/null
timeout 60 bash -c "$(declare -f boot); disk=$disk; boot check" > "$found" 2>&1
rm "$disk"
result=$(grep -aoE 'Moved [0-9]+ back|no such run' "$found")
if grep -aq 'CONTENTS KEPT' "$found" && grep -aq 'PLACES RESTORED' "$found"; then
  echo "cut at $1 ms: ok ($result)"
else
  echo "cut at $1 ms: FAILED"; cat "$found"; exit 1
fi
