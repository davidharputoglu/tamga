#!/bin/sh
set -e
mkdir -p out
printf '#!/bin/sh\necho "docs-essai 0.5"\n' > out/docs-essai
chmod 755 out/docs-essai
