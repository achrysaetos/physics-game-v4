#!/bin/bash
# Two CPU slots shared by every agent on this 4-core machine.
mkdir -p /tmp/slots
while true; do
  for s in 1 2; do
    exec 9>/tmp/slots/$s
    if flock -n 9; then exec nice -n 10 "$@"; fi
  done
  sleep 2
done
