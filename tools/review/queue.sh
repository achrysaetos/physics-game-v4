#!/bin/bash
# queue.sh BUILD_DIR LIST : each line of LIST is "name take key=value ..."; two run at once, finished ones are skipped.
export OUT=$1 TOOLS=$(dirname "$(realpath "$0")")
one() { name=$1; shift; d=$OUT/$name; [ -f $d/done ] && exit 0; mkdir -p $d
  for try in 1 2; do ( cd $TOOLS/../../web && timeout 7200 node tools/capture.mjs takes/$1.mjs $d "${@:2}" ) > $d/log.txt 2>&1 && { touch $d/done; break; }; done; echo "$(date +%T) $name $([ -f $d/done ] && echo ok || echo FAILED) $(tail -1 $d/log.txt)" >> $OUT/queue.log; }
export -f one
grep -v '^#' $2 | grep . | xargs -P ${JOBS:-2} -I{} bash -c 'one {}'
