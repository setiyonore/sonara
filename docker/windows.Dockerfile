# Kompilasi silang ke Windows (x86_64-pc-windows-gnu) dari Linux.
# Rilis resmi sebaiknya tetap dibangun dengan MSVC lewat GitHub Actions.
FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates gcc g++ libc6-dev gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 \
 && rm -rf /var/lib/apt/lists/*
ENV CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
WORKDIR /work
