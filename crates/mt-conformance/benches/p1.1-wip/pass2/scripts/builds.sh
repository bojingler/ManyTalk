#!/usr/bin/env bash
# Both builds of pass 2 in one lock hold (NOQUIET): the merged tree's, then 4ff745d's.
set -eu
DIR=/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1
"$DIR/build_merged.sh"
"$DIR/build_base.sh"
