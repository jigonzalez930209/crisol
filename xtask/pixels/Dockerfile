# The reference pixel environment (PIX-ENV-01/04): Ubuntu 24.04 with Mesa's software
# Vulkan driver. The tag includes the Cargo.lock hash, so a dependency change builds a
# new image instead of reusing an old renderer.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential \
    ca-certificates \
    curl \
    git \
    libfontconfig1-dev \
    libgl1-mesa-dev \
    libssl-dev \
    libwayland-dev \
    libx11-dev \
    libxcursor-dev \
    libxi-dev \
    libxkbcommon-dev \
    libxrandr-dev \
    mesa-vulkan-drivers \
    pkg-config \
    vulkan-tools \
    libvulkan1 \
    && rm -rf /var/lib/apt/lists/*

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --profile minimal --default-toolchain 1.97.1

ENV PATH="/root/.cargo/bin:${PATH}"
ENV VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json

WORKDIR /work
