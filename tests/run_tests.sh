#!/bin/bash

set -u

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

shopt -s nullglob
TEST_SCRIPTS=("$SCRIPT_DIR"/test_*.sh)
shopt -u nullglob

if [ ${#TEST_SCRIPTS[@]} -eq 0 ]; then
    echo "No test scripts found matching test_*.sh in $SCRIPT_DIR"
    exit 1
fi

passed=0
failed=0

for test_script in "${TEST_SCRIPTS[@]}"; do
    script_name="$(basename "$test_script")"
    echo "========================================"
    echo "Running $script_name"
    echo "========================================"

    if bash "$test_script"; then
        ((passed++))
    else
        ((failed++))
    fi

    echo ""
done

echo "========================================"
echo "All test scripts complete"
echo "Passed: $passed"
echo "Failed: $failed"
echo "========================================"

[ $failed -eq 0 ]
