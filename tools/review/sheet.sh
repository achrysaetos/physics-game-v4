#!/bin/bash
# sheet.sh FILM OUT.jpg FROM TO N COLS [CROP] : N evenly spaced pictures with the film's time on each
F=$1; O=$2; A=$3; B=$4; N=$5; C=$6; CR=${7:-iw:ih:0:0}; W=${W:-480}
R=$(python3 -c "print($N/($B-$A))")
ffmpeg -y -loglevel error -ss $A -t $(python3 -c "print($B-$A)") -copyts -i $F -vf "crop=$CR,fps=$R:start_time=$A,scale=$W:-2,drawtext=text='%{pts\:hms}':x=6:y=6:fontsize=18:fontcolor=white:box=1:boxcolor=black@0.6,tile=${C}x$(( (N+C-1)/C ))" -frames:v 1 -q:v 3 $O
