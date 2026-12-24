# Lingkungan build Android (JDK 17, SDK 36, NDK 27, Node 22).
#
# Android SDK dan NDK memakai lisensi Google yang harus kamu setujui sendiri.
# Baca dulu https://developer.android.com/studio/terms, lalu bangun dengan:
#   docker build --build-arg SETUJU_LISENSI_ANDROID=ya -t sonara-android-builder -f docker/android.Dockerfile docker
FROM node:22-bookworm-slim
ARG SETUJU_LISENSI_ANDROID=tidak
ARG CMDLINE_TOOLS=13114758
RUN if [ "$SETUJU_LISENSI_ANDROID" != "ya" ]; then \
      echo "Setujui lisensi Android SDK dulu, lihat catatan di atas berkas ini." >&2; exit 1; fi
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl unzip openjdk-17-jdk-headless gcc libc6-dev \
 && rm -rf /var/lib/apt/lists/*
ENV ANDROID_HOME=/opt/android-sdk JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
RUN mkdir -p "$ANDROID_HOME/cmdline-tools" \
 && curl -fsSLo /tmp/tools.zip "https://dl.google.com/android/repository/commandlinetools-linux-${CMDLINE_TOOLS}_latest.zip" \
 && unzip -q /tmp/tools.zip -d "$ANDROID_HOME/cmdline-tools" \
 && mv "$ANDROID_HOME/cmdline-tools/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest" \
 && rm /tmp/tools.zip \
 && yes | "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" --licenses >/dev/null \
 && "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "platform-tools" "platforms;android-36" "build-tools;36.0.0" "ndk;27.1.12297006"
WORKDIR /work
