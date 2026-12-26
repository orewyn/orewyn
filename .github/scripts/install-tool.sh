#!/bin/sh
# Installs the tools that a workflow names, each as a release file with a fixed
# checksum: install-tool.sh nextest actionlint. To update a tool, change its
# address and its checksum together.
set -eu

bin="${RUNNER_TEMP:?}/tools"
mkdir -p "$bin"

install_tool() { # <address> <sha256> <program>
    archive="$bin/$3.tar.gz"
    curl --fail --silent --show-error --location --proto '=https' --retry 5 --output "$archive" "$1"
    echo "$2  $archive" | sha256sum --check --quiet
    # The program lies at the top of the archive or in one folder.
    tar --extract --gzip --file "$archive" --directory "$bin" --transform 's|.*/||' --wildcards "$3" "*/$3" 2>/dev/null || true
    rm "$archive"
    test -x "$bin/$3"
}

github="https://github.com"
for tool in "$@"; do
    case "$tool" in
    nextest)
        install_tool "$github/nextest-rs/nextest/releases/download/cargo-nextest-0.9.154/cargo-nextest-0.9.154-x86_64-unknown-linux-gnu.tar.gz" \
            4168dffaa1d41dd9490c7027e4f59fe654d0a139cebcc96bf418d42c7c4b0e31 cargo-nextest ;;
    deny)
        install_tool "$github/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz" \
            f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c cargo-deny ;;
    actionlint)
        install_tool "$github/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz" \
            8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 actionlint ;;
    zizmor)
        install_tool "$github/zizmorcore/zizmor/releases/download/v1.33.1/zizmor-x86_64-unknown-linux-gnu.tar.gz" \
            3e6a301c7a820a2501915f5a9de8c0486da82bdec7965f068477538a98743d43 zizmor ;;
    *)
        echo "install-tool.sh does not know $tool" >&2
        exit 1 ;;
    esac
done
echo "$bin" >> "${GITHUB_PATH:?}"
