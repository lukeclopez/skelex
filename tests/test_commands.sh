#!/bin/bash
# Comprehensive test script for skelex CLI commands
# Tests all commands documented in README.md against test_index.db

SKELEX="./target/release/skelex"
DB="./tests/data/test_index.db"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

passed=0
failed=0

run_test() {
    local name="$1"
    local cmd="$2"
    local expect_success="${3:-true}"
    
    echo -n "Testing: $name... "
    
    if output=$(eval "$cmd" 2>&1); then
        if [ "$expect_success" = "true" ]; then
            echo -e "${GREEN}PASSED${NC}"
            ((passed++))
        else
            echo -e "${RED}FAILED${NC} (expected failure)"
            ((failed++))
        fi
    else
        if [ "$expect_success" = "false" ]; then
            echo -e "${GREEN}PASSED${NC} (expected failure)"
            ((passed++))
        else
            echo -e "${RED}FAILED${NC}"
            echo "  Output: $output"
            ((failed++))
        fi
    fi
}

run_test_pattern() {
    local name="$1"
    local cmd="$2"
    local pattern="$3"
    
    echo -n "Testing: $name... "
    
    if output=$(eval "$cmd" 2>&1); then
        if echo "$output" | grep -qE "$pattern"; then
            echo -e "${GREEN}PASSED${NC}"
            ((passed++))
        else
            echo -e "${RED}FAILED${NC} (pattern '$pattern' not found)"
            ((failed++))
        fi
    else
        echo -e "${RED}FAILED${NC} (command error)"
        echo "  Output: $output"
        ((failed++))
    fi
}

echo "========================================"
echo "  Skelex CLI Test Suite"
echo "========================================"
echo ""

if [ ! -f "$SKELEX" ]; then
    echo -e "${RED}Binary not found. Run: cargo build --release${NC}"
    exit 1
fi

if [ ! -f "$DB" ]; then
    echo -e "${RED}Database not found: $DB${NC}"
    exit 1
fi

echo -e "${YELLOW}=== Help Commands ===${NC}"
run_test "help" "$SKELEX --help"
run_test "help index" "$SKELEX index --help"
run_test "help query" "$SKELEX query --help"
run_test "help viz" "$SKELEX viz --help"
run_test "help stats" "$SKELEX stats --help"
run_test "help callers" "$SKELEX callers --help"
run_test "help callees" "$SKELEX callees --help"
run_test "help mcp" "$SKELEX mcp --help"
run_test "help setup" "$SKELEX setup --help"

echo ""
echo -e "${YELLOW}=== Stats Command ===${NC}"
run_test_pattern "stats basic" "$SKELEX stats $DB" "Modules:"
run_test_pattern "stats functions" "$SKELEX stats $DB" "Functions:"
run_test_pattern "stats edges" "$SKELEX stats $DB" "Edges:"
run_test_pattern "stats files" "$SKELEX stats $DB" "Files:"
run_test_pattern "stats top modules" "$SKELEX stats $DB" "Top modules"

echo ""
echo -e "${YELLOW}=== Query Commands ===${NC}"
run_test_pattern "query: Logger" "$SKELEX query Logger --database $DB" "Logger"
run_test_pattern "query: GenServer" "$SKELEX query GenServer --database $DB" "GenServer"
run_test_pattern "query: Repo" "$SKELEX query Repo --database $DB" "Repo"
run_test_pattern "query with limit" "$SKELEX query Logger --database $DB -n 5" "Logger"
run_test_pattern "query centrality" "$SKELEX query Controller --database $DB --mode centrality" "Results|No results"
run_test_pattern "query dependencies" "$SKELEX query Repo --database $DB --mode dependencies" "Results|No results"
run_test_pattern "query dependents" "$SKELEX query Repo --database $DB --mode dependents" "Results|No results"
run_test "query no results" "$SKELEX query XyzNonExistent123 --database $DB"

echo ""
echo -e "${YELLOW}=== Callers/Callees Commands ===${NC}"
run_test "callers basic" "$SKELEX callers 'QRGoat.Repo.get/2' --database $DB"
run_test "callers depth 2" "$SKELEX callers 'QRGoat.Repo.get/2' --database $DB -d 2"
run_test "callers depth 3" "$SKELEX callers 'QRGoat.Repo.get/2' --database $DB -d 3"
run_test "callees basic" "$SKELEX callees 'QRGoat.Repo.get/2' --database $DB"
run_test "callees depth 2" "$SKELEX callees 'QRGoat.Repo.get/2' --database $DB -d 2"

echo ""
echo -e "${YELLOW}=== Viz Commands ===${NC}"
run_test "viz DOT" "$SKELEX viz $DB -o test.dot -F dot"
run_test_pattern "DOT valid" "cat test.dot" "digraph G"

run_test "viz JSON" "$SKELEX viz $DB -o test.json -F json"
run_test_pattern "JSON has nodes" "cat test.json" '"nodes"'
run_test_pattern "JSON has edges" "cat test.json" '"edges"'

run_test "viz with filter" "$SKELEX viz $DB -o test_filter.dot -F dot --filter Repo"
run_test_pattern "filtered DOT" "cat test_filter.dot" "Repo"

if command -v dot &> /dev/null; then
    # Use filter for SVG to reduce graph size (graphviz struggles with large graphs)
    run_test "viz SVG (filtered)" \
        "$SKELEX viz $DB -o test.svg -F svg --filter Repo"
    
    run_test_pattern "viz SVG valid" \
        "head -5 test.svg" \
        "svg|xml"
else
    echo -e "${YELLOW}Skipping SVG (graphviz not installed)${NC}"
fi

rm -f test.dot test.json test.svg test_filter.dot

echo ""
echo -e "${YELLOW}=== Setup Command ===${NC}"
SETUP_DIR=$(mktemp -d)
run_test "setup generates configs" "$SKELEX setup --output $SETUP_DIR"
run_test_pattern "windsurf config exists" "cat $SETUP_DIR/.windsurf/mcp.json" '"mcpServers"'
run_test_pattern "cursor config exists" "cat $SETUP_DIR/.cursor/mcp.json" '"mcpServers"'
run_test_pattern "claude config exists" "cat $SETUP_DIR/.claude/CLAUDE.md" 'Skelex MCP'
rm -rf $SETUP_DIR

echo ""
echo -e "${YELLOW}=== Error Handling ===${NC}"
run_test "missing db error" "$SKELEX stats nonexistent.db" "false"

echo ""
echo "========================================"
echo -e "  Results: ${GREEN}$passed passed${NC}, ${RED}$failed failed${NC}"
echo "========================================"

[ $failed -eq 0 ]
