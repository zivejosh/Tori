# 2. Write the whole plan first, then finish moves in batches

December 2026. Accepted.

## Why this came up

A move must be in the journal before it happens, and must survive a power cut once it is called done. Doing both for each file takes several waits for the disk per file.

## Decision

Write every move of a run as pending in one durable step. Then move 256 files, sync the folders they left and entered, and mark those 256 done.

## What follows

- After a crash, up to 256 files may have moved while still marked pending. The next start finds out where each one is, so this is safe.
- Moving 100,000 files on an SSD takes about 8 seconds instead of under one. That is the price of surviving a power cut.
- `dev/vm-test.sh` tests it by cutting the power of a virtual machine.
