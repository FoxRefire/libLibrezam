#!/usr/bin/env bash
# Cross-compile liblibrezam for Android with the NDK clang toolchain.
# Produces jniLibs-style shared and static libraries plus the C header.
set -euo pipefail

root=$(cd "$(dirname "$0")" && pwd)
cd "$root"

ndk=${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-${ANDROID_NDK:-}}}
if [[ -z "$ndk" ]]; then
  echo "Set ANDROID_NDK_HOME to the Android NDK directory." >&2
  exit 1
fi
if [[ ! -d "$ndk" ]]; then
  echo "Android NDK not found: $ndk" >&2
  exit 1
fi

api=${ANDROID_API:-26}
if [[ "$api" -lt 26 ]]; then
  echo "ANDROID_API must be 26 or newer (AAudio)." >&2
  exit 1
fi

host_tag=$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)
case "$host_tag" in
  linux-x86_64|linux-aarch64|darwin-x86_64|darwin-arm64) ;;
  linux-arm64) host_tag=linux-aarch64 ;;
  darwin-aarch64) host_tag=darwin-arm64 ;;
  *)
    echo "Unsupported NDK host: $host_tag" >&2
    exit 1
    ;;
esac

toolchain="$ndk/toolchains/llvm/prebuilt/$host_tag"
if [[ ! -d "$toolchain/bin" ]]; then
  echo "NDK LLVM toolchain not found: $toolchain" >&2
  exit 1
fi

profile=${ANDROID_BUILD_PROFILE:-release}
cargo_profile=()
if [[ "$profile" == "release" ]]; then
  cargo_profile=(--release)
elif [[ "$profile" != "debug" ]]; then
  echo "ANDROID_BUILD_PROFILE must be release or debug." >&2
  exit 1
fi

declare -A rust_target_for=()
declare -A clang_prefix_for=()
rust_target_for[arm64-v8a]=aarch64-linux-android
clang_prefix_for[arm64-v8a]=aarch64-linux-android
rust_target_for[armeabi-v7a]=armv7-linux-androideabi
clang_prefix_for[armeabi-v7a]=armv7a-linux-androideabi
rust_target_for[x86_64]=x86_64-linux-android
clang_prefix_for[x86_64]=x86_64-linux-android
rust_target_for[x86]=i686-linux-android
clang_prefix_for[x86]=i686-linux-android

abis=("$@")
if [[ ${#abis[@]} -eq 0 ]]; then
  abis=(arm64-v8a armeabi-v7a x86_64 x86)
fi

rust_targets=()
for abi in "${abis[@]}"; do
  if [[ -z "${rust_target_for[$abi]+x}" ]]; then
    echo "Unknown ABI '$abi'. Expected: arm64-v8a armeabi-v7a x86_64 x86" >&2
    exit 1
  fi
  rust_targets+=("${rust_target_for[$abi]}")
done

if ! command -v cmake >/dev/null 2>&1; then
  echo "cmake is required. songrec-lib pulls in aws-lc, which builds with CMake." >&2
  exit 1
fi

if command -v rustup >/dev/null 2>&1; then
  rustup target add "${rust_targets[@]}"
fi

export ANDROID_NDK_HOME="$ndk"
export ANDROID_NDK_ROOT="$ndk"
export ANDROID_NDK="$ndk"
export ANDROID_PLATFORM="android-$api"
# CMake 4 rejects projects that only declare compatibility below 3.5.
export CMAKE_POLICY_VERSION_MINIMUM="${CMAKE_POLICY_VERSION_MINIMUM:-3.5}"
export PATH="$toolchain/bin:$PATH"

target_dir=${CARGO_TARGET_DIR:-$root/target}
out_root="$target_dir/android"
mkdir -p "$out_root/include"
cp "$root/include/liblibrezam.h" "$out_root/include/liblibrezam.h"

for abi in "${abis[@]}"; do
  rust_target=${rust_target_for[$abi]}
  clang_prefix=${clang_prefix_for[$abi]}
  cc="$toolchain/bin/${clang_prefix}${api}-clang"
  cxx="$toolchain/bin/${clang_prefix}${api}-clang++"
  ar="$toolchain/bin/llvm-ar"
  ranlib="$toolchain/bin/llvm-ranlib"
  if [[ ! -x "$cc" || ! -x "$cxx" ]]; then
    echo "NDK compiler not found for $abi (API $api): $cc" >&2
    exit 1
  fi

  env_suffix=${rust_target//-/_}
  env_suffix_upper=$(printf '%s' "$env_suffix" | tr '[:lower:]' '[:upper:]')
  export "CC_${env_suffix}=$cc"
  export "CXX_${env_suffix}=$cxx"
  export "AR_${env_suffix}=$ar"
  export "RANLIB_${env_suffix}=$ranlib"
  export "CARGO_TARGET_${env_suffix_upper}_LINKER=$cc"
  export ANDROID_ABI="$abi"

  echo "Building $abi ($rust_target, API $api, $profile)"
  cargo rustc \
    --manifest-path "$root/Cargo.toml" \
    --target "$rust_target" \
    --features c-api \
    "${cargo_profile[@]}" \
    --crate-type cdylib \
    --crate-type staticlib

  artifact_dir="$target_dir/$rust_target/$profile"
  jni_dir="$out_root/jniLibs/$abi"
  mkdir -p "$jni_dir"
  cp "$artifact_dir/libliblibrezam.so" "$jni_dir/liblibrezam.so"
  cp "$artifact_dir/libliblibrezam.a" "$jni_dir/liblibrezam.a"
  if [[ "$profile" == "release" ]]; then
    "$toolchain/bin/llvm-strip" --strip-unneeded "$jni_dir/liblibrezam.so"
  fi
  if [[ "$abi" == "arm64-v8a" || "$abi" == "x86_64" ]]; then
    readelf="$toolchain/bin/llvm-readelf"
    # awk exits after the first LOAD line, so readelf may die with SIGPIPE.
    align=$("$readelf" -l "$jni_dir/liblibrezam.so" | awk '/LOAD/ { print $NF; exit }') || true
    if [[ "$align" != "0x4000" && "$align" != "16384" ]]; then
      echo "Expected 16 KB page alignment for $jni_dir/liblibrezam.so, found '$align'." >&2
      exit 1
    fi
  fi
done

echo "Android libraries: $out_root/jniLibs"
echo "C header: $out_root/include/liblibrezam.h"
