#!/usr/bin/env bash
# Version bump script for Quanteon workspace
# Usage: ./scripts/version.sh [patch|minor|major|pre-alpha|pre-beta|pre-rc|release] [--dry-run]

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Configuration
WORKSPACE_TOML="cargo-workspace.toml"
DRY_RUN=false
VERBOSE=false

# Scopes for conventional commits
SCOPES=("distributions" "rng" "stats" "compute" "data" "portfolio" "calibration" "api" "cli" "viz" "backtest")

# Help function
usage() {
    cat << EOF
Usage: $0 <command> [options]

Commands:
    patch           Bump patch version (0.1.0 -> 0.1.1)
    minor           Bump minor version (0.1.0 -> 0.2.0)
    major           Bump major version (0.1.0 -> 1.0.0)
    pre-alpha       Bump pre-release alpha (0.1.0 -> 0.1.1-alpha.0)
    pre-beta        Bump pre-release beta (0.1.0 -> 0.1.1-beta.0)
    pre-rc          Bump pre-release rc (0.1.0 -> 0.1.1-rc.0)
    release         Promote pre-release to stable (0.1.1-rc.0 -> 0.1.1)
    get             Print current version
    set <version>   Set specific version (e.g., 1.2.3-beta.1)

Options:
    --dry-run       Show what would be changed without making changes
    --verbose       Verbose output
    -h, --help      Show this help

Examples:
    $0 patch
    $0 minor --dry-run
    $0 pre-beta
    $0 release
    $0 set 2.0.0
EOF
}

# Logging functions
log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_debug() { [[ "$VERBOSE" == "true" ]] && echo -e "${BLUE}[DEBUG]${NC} $*"; }

# Parse arguments
COMMAND=""
VERSION_ARG=""

while [[ $# -gt 0 ]]; do
    case $1 in
        --dry-run)
            DRY_RUN=true
            shift
            ;;
        --verbose)
            VERBOSE=true
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        patch|minor|major|pre-alpha|pre-beta|pre-rc|release|get|set)
            COMMAND="$1"
            shift
            if [[ "$COMMAND" == "set" && $# -gt 0 ]]; then
                VERSION_ARG="$1"
                shift
            fi
            ;;
        *)
            log_error "Unknown option: $1"
            usage
            exit 1
            ;;
    esac
done

if [[ -z "$COMMAND" ]]; then
    log_error "No command specified"
    usage
    exit 1
fi

# Check if workspace toml exists
if [[ ! -f "$WORKSPACE_TOML" ]]; then
    log_error "Workspace file not found: $WORKSPACE_TOML"
    exit 1
fi

# Extract current version from workspace toml
get_current_version() {
    grep '^version = ' "$WORKSPACE_TOML" | head -1 | sed 's/version = "\(.*\)"/\1/'
}

# Parse version string into components
# Returns: MAJOR MINOR PATCH PRE_RELEASE
parse_version() {
    local version="$1"
    local major minor patch pre_release=""

    # Handle pre-release suffix
    if [[ "$version" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)-(.+)$ ]]; then
        major="${BASH_REMATCH[1]}"
        minor="${BASH_REMATCH[2]}"
        patch="${BASH_REMATCH[3]}"
        pre_release="${BASH_REMATCH[4]}"
    elif [[ "$version" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
        major="${BASH_REMATCH[1]}"
        minor="${BASH_REMATCH[2]}"
        patch="${BASH_REMATCH[3]}"
        pre_release=""
    else
        log_error "Invalid version format: $version"
        exit 1
    fi

    echo "$major $minor $patch $pre_release"
}

# Format version components back to string
format_version() {
    local major="$1"
    local minor="$2"
    local patch="$3"
    local pre_release="$4"

    if [[ -n "$pre_release" ]]; then
        echo "${major}.${minor}.${patch}-${pre_release}"
    else
        echo "${major}.${minor}.${patch}"
    fi
}

# Bump version based on command
bump_version() {
    local current_version="$1"
    local command="$2"

    read -r major minor patch pre_release <<< "$(parse_version "$current_version")"

    case "$command" in
        patch)
            if [[ -n "$pre_release" ]]; then
                # If pre-release, just drop the pre-release suffix
                patch=$((patch + 1))
                pre_release=""
            else
                patch=$((patch + 1))
            fi
            ;;
        minor)
            minor=$((minor + 1))
            patch=0
            pre_release=""
            ;;
        major)
            major=$((major + 1))
            minor=0
            patch=0
            pre_release=""
            ;;
        pre-alpha)
            if [[ -n "$pre_release" && "$pre_release" =~ ^alpha\.([0-9]+)$ ]]; then
                # Increment alpha number
                local num="${BASH_REMATCH[1]}"
                pre_release="alpha.$((num + 1))"
            else
                patch=$((patch + 1))
                pre_release="alpha.0"
            fi
            ;;
        pre-beta)
            if [[ -n "$pre_release" && "$pre_release" =~ ^beta\.([0-9]+)$ ]]; then
                local num="${BASH_REMATCH[1]}"
                pre_release="beta.$((num + 1))"
            elif [[ -n "$pre_release" && "$pre_release" =~ ^alpha\.([0-9]+)$ ]]; then
                # Promote alpha to beta
                pre_release="beta.0"
            else
                patch=$((patch + 1))
                pre_release="beta.0"
            fi
            ;;
        pre-rc)
            if [[ -n "$pre_release" && "$pre_release" =~ ^rc\.([0-9]+)$ ]]; then
                local num="${BASH_REMATCH[1]}"
                pre_release="rc.$((num + 1))"
            elif [[ -n "$pre_release" && "$pre_release" =~ ^(alpha|beta)\.([0-9]+)$ ]]; then
                # Promote alpha/beta to rc
                pre_release="rc.0"
            else
                patch=$((patch + 1))
                pre_release="rc.0"
            fi
            ;;
        release)
            if [[ -n "$pre_release" ]]; then
                # Drop pre-release suffix
                pre_release=""
            else
                log_warn "Already a stable release, bumping patch instead"
                patch=$((patch + 1))
            fi
            ;;
        set)
            if [[ -z "$VERSION_ARG" ]]; then
                log_error "Version argument required for 'set' command"
                exit 1
            fi
            # Validate version format
            if [[ ! "$VERSION_ARG" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.]+)?$ ]]; then
                log_error "Invalid version format: $VERSION_ARG"
                exit 1
            fi
            echo "$VERSION_ARG"
            return
            ;;
        get)
            echo "$current_version"
            return
            ;;
        *)
            log_error "Unknown command: $command"
            exit 1
            ;;
    esac

    format_version "$major" "$minor" "$patch" "$pre_release"
}

# Update version in a Cargo.toml file
update_cargo_toml() {
    local file="$1"
    local new_version="$2"

    if [[ ! -f "$file" ]]; then
        log_warn "File not found: $file"
        return
    fi

    # Skip files that use workspace version inheritance
    if grep -q 'version = { workspace = true }' "$file"; then
        log_debug "Skipping $file (uses workspace version inheritance)"
        return
    fi

    log_debug "Updating $file to version $new_version"

    if [[ "$DRY_RUN" == "true" ]]; then
        # Show what would change
        local current=$(grep '^version = ' "$file" | head -1 | sed 's/version = "\(.*\)"/\1/')
        echo "  $file: $current -> $new_version"
    else
        # Use sed to replace version line
        sed -i "s/^version = \".*\"/version = \"$new_version\"/" "$file"
    fi
}

# Update version in workspace toml
update_workspace_toml() {
    local new_version="$1"
    log_debug "Updating workspace version to $new_version"

    if [[ "$DRY_RUN" == "true" ]]; then
        local current=$(grep '^version = ' "$WORKSPACE_TOML" | head -1 | sed 's/version = "\(.*\)"/\1/')
        echo "  $WORKSPACE_TOML: $current -> $new_version"
    else
        sed -i "s/^version = \".*\"/version = \"$new_version\"/" "$WORKSPACE_TOML"
    fi
}

# Find all Cargo.toml files in workspace members
find_cargo_tomls() {
    # Get workspace members from cargo metadata (requires jq)
    if command -v jq >/dev/null 2>&1; then
        cargo metadata --format-version=1 2>/dev/null | jq -r '.packages[] | .manifest_path' | sort -u
    else {
        # Fallback: find Cargo.toml files in known workspace member directories
        # Use cargo-workspace.toml members as reference - parse only the members array
        local members=$(sed -n '/^members = \[/,/^\]/p' "$WORKSPACE_TOML" | grep -o '"[^"]*"' | tr -d '"' | tr '\n' ' ')
        for member in $members; do
            # Handle special case: quanteon-calibration -> quanteon-model-calibration
            local dir="$member"
            if [[ "$member" == "quanteon-calibration" && -d "quanteon-model-calibration" ]]; then
                dir="quanteon-model-calibration"
            fi
            if [[ -f "$dir/Cargo.toml" ]]; then
                echo "$dir/Cargo.toml"
            fi
        done
        # Also check for nested workspaces (like quanteon-viz)
        if [[ -f "quanteon-viz/Cargo.toml" ]]; then
            # Read nested workspace members
            local nested_members=$(sed -n '/^members = \[/,/^\]/p' "quanteon-viz/Cargo.toml" | grep -o '"[^"]*"' | tr -d '"')
            for member in $nested_members; do
                if [[ -f "quanteon-viz/$member/Cargo.toml" ]]; then
                    echo "quanteon-viz/$member/Cargo.toml"
                fi
            done
        fi
    }
    fi
}

# Main execution
main() {
    local current_version=$(get_current_version)
    log_info "Current version: $current_version"

    local new_version=$(bump_version "$current_version" "$COMMAND")

    if [[ "$COMMAND" == "get" ]]; then
        echo "$new_version"
        exit 0
    fi

    if [[ "$new_version" == "$current_version" ]]; then
        log_warn "Version unchanged"
        exit 0
    fi

    log_info "New version: $new_version"

    if [[ "$DRY_RUN" == "true" ]]; then
        log_warn "DRY RUN - no changes will be made"
    fi

    # Update workspace toml
    update_workspace_toml "$new_version"

    # Update all member Cargo.toml files
    local cargo_files=$(find_cargo_tomls)
    log_debug "Found cargo files: $cargo_files"
    for file in $cargo_files; do
        update_cargo_toml "$file" "$new_version"
    done

    # Also update any Cargo.toml in root
    if [[ -f "Cargo.toml" ]]; then
        update_cargo_toml "Cargo.toml" "$new_version"
    fi

    if [[ "$DRY_RUN" == "true" ]]; then
        log_info "Dry run complete. Would update version to: $new_version"
    else
        log_success "Version updated to $new_version"

        # Verify all files updated
        log_info "Verifying updates..."
        local all_good=true
        for file in $cargo_files; do
            # Skip files that use workspace version inheritance
            if grep -q 'version = { workspace = true }' "$file" 2>/dev/null; then
                continue
            fi
            local v=$(grep '^version = ' "$file" | head -1 | sed 's/version = "\(.*\)"/\1/')
            if [[ "$v" != "$new_version" ]]; then
                log_error "Version mismatch in $file: expected $new_version, got $v"
                all_good=false
            fi
        done

        local v=$(grep '^version = ' "$WORKSPACE_TOML" | head -1 | sed 's/version = "\(.*\)"/\1/')
        if [[ "$v" != "$new_version" ]]; then
            log_error "Version mismatch in $WORKSPACE_TOML: expected $new_version, got $v"
            all_good=false
        fi

        if [[ "$all_good" == "true" ]]; then
            log_success "All versions updated successfully"
        else
            log_error "Some versions not updated correctly"
            exit 1
        fi
    fi
}

main "$@"