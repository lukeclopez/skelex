#!/bin/bash
# MCP Server test script for skelex
# Tests MCP protocol compliance and tool functionality

SKELEX="./target/release/skelex"
DB="./tests/data/test_index.db"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

passed=0
failed=0

send_mcp() {
    local request="$1"
    echo "$request" | $SKELEX mcp --database "$DB" --stdio 2>/dev/null
}

run_mcp_test() {
    local name="$1"
    local request="$2"
    local pattern="$3"
    
    echo -n "Testing: $name... "
    
    local response
    response=$(send_mcp "$request")
    
    if echo "$response" | grep -qE "$pattern"; then
        echo -e "${GREEN}PASSED${NC}"
        ((passed++))
    else
        echo -e "${RED}FAILED${NC}"
        echo "  Pattern '$pattern' not found in response"
        echo "  Response: ${response:0:200}..."
        ((failed++))
    fi
}

run_mcp_error_test() {
    local name="$1"
    local request="$2"
    
    echo -n "Testing: $name... "
    
    local response
    response=$(send_mcp "$request")
    
    if echo "$response" | grep -qE '"isError":true|"error"'; then
        echo -e "${GREEN}PASSED${NC} (error expected)"
        ((passed++))
    else
        echo -e "${RED}FAILED${NC} (expected error response)"
        ((failed++))
    fi
}

echo "========================================"
echo "  Skelex MCP Server Test Suite"
echo "========================================"
echo ""

# Check prerequisites
if [ ! -f "$SKELEX" ]; then
    echo -e "${RED}Binary not found. Run: cargo build --release${NC}"
    exit 1
fi

if [ ! -f "$DB" ]; then
    echo -e "${RED}Database not found: $DB${NC}"
    exit 1
fi

echo -e "${YELLOW}=== MCP Protocol Tests ===${NC}"

# Initialize
run_mcp_test "initialize" \
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{"roots":{"listChanged":false}},"clientInfo":{"name":"test","version":"1.0"}}}' \
    '"protocolVersion":"2024-11-05"'

# Ping
run_mcp_test "ping" \
    '{"jsonrpc":"2.0","id":2,"method":"ping"}' \
    '"result":\{\}'

# Tools list
run_mcp_test "tools/list returns tools" \
    '{"jsonrpc":"2.0","id":3,"method":"tools/list"}' \
    '"tools":\['

run_mcp_test "tools/list has search_code" \
    '{"jsonrpc":"2.0","id":4,"method":"tools/list"}' \
    '"name":"search_code"'

run_mcp_test "tools/list has get_impact_graph" \
    '{"jsonrpc":"2.0","id":5,"method":"tools/list"}' \
    '"name":"get_impact_graph"'

run_mcp_test "tools/list has get_skeleton" \
    '{"jsonrpc":"2.0","id":6,"method":"tools/list"}' \
    '"name":"get_skeleton"'

run_mcp_test "tools/list has get_context_capsule" \
    '{"jsonrpc":"2.0","id":7,"method":"tools/list"}' \
    '"name":"get_context_capsule"'

echo ""
echo -e "${YELLOW}=== Tool: search_code ===${NC}"

run_mcp_test "search_code basic" \
    '{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"search_code","arguments":{"query":"Repo"}}}' \
    'Repo'

run_mcp_test "search_code with limit" \
    '{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"search_code","arguments":{"query":"Repo","limit":5}}}' \
    'results'

run_mcp_test "search_code centrality mode" \
    '{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"search_code","arguments":{"query":"Controller","mode":"centrality"}}}' \
    '"isError":false'

echo ""
echo -e "${YELLOW}=== Tool: index_status ===${NC}"

run_mcp_test "index_status" \
    '{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"index_status"}}' \
    'Modules:'

run_mcp_test "index_status has functions" \
    '{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"index_status"}}' \
    'Functions:'

echo ""
echo -e "${YELLOW}=== Tool: find_callers ===${NC}"

run_mcp_test "find_callers basic" \
    '{"jsonrpc":"2.0","id":30,"method":"tools/call","params":{"name":"find_callers","arguments":{"function":"QRGoat.Repo.get/2"}}}' \
    '"isError":false'

run_mcp_test "find_callers with depth" \
    '{"jsonrpc":"2.0","id":31,"method":"tools/call","params":{"name":"find_callers","arguments":{"function":"QRGoat.Repo.get/2","depth":2}}}' \
    'Level'

echo ""
echo -e "${YELLOW}=== Tool: find_callees ===${NC}"

run_mcp_test "find_callees basic" \
    '{"jsonrpc":"2.0","id":40,"method":"tools/call","params":{"name":"find_callees","arguments":{"function":"QRGoat.Repo.get/2"}}}' \
    '"isError":false'

echo ""
echo -e "${YELLOW}=== Tool: get_impact_graph ===${NC}"

run_mcp_test "get_impact_graph tree format" \
    '{"jsonrpc":"2.0","id":50,"method":"tools/call","params":{"name":"get_impact_graph","arguments":{"symbol":"QRGoat.Repo.get/2","format":"tree"}}}' \
    'Impact Analysis'

run_mcp_test "get_impact_graph list format" \
    '{"jsonrpc":"2.0","id":51,"method":"tools/call","params":{"name":"get_impact_graph","arguments":{"symbol":"QRGoat.Repo.get/2","format":"list"}}}' \
    '\[L[0-9]\]'

run_mcp_test "get_impact_graph mermaid format" \
    '{"jsonrpc":"2.0","id":52,"method":"tools/call","params":{"name":"get_impact_graph","arguments":{"symbol":"QRGoat.Repo.get/2","format":"mermaid"}}}' \
    'flowchart BT'

echo ""
echo -e "${YELLOW}=== Tool: get_skeleton ===${NC}"

# Find a real file to test with
TEST_FILE=$(find /Users/lukelopez/Development/QRGOAT -name "*.ex" -type f 2>/dev/null | head -1)
if [ -n "$TEST_FILE" ]; then
    run_mcp_test "get_skeleton minimal" \
        "{\"jsonrpc\":\"2.0\",\"id\":60,\"method\":\"tools/call\",\"params\":{\"name\":\"get_skeleton\",\"arguments\":{\"files\":[\"$TEST_FILE\"],\"detail\":\"minimal\"}}}" \
        'defmodule'

    run_mcp_test "get_skeleton standard" \
        "{\"jsonrpc\":\"2.0\",\"id\":61,\"method\":\"tools/call\",\"params\":{\"name\":\"get_skeleton\",\"arguments\":{\"files\":[\"$TEST_FILE\"],\"detail\":\"standard\"}}}" \
        'Token reduction'
else
    echo -e "${YELLOW}Skipping get_skeleton tests (no .ex files found)${NC}"
fi

echo ""
echo -e "${YELLOW}=== Tool: get_context_capsule ===${NC}"

run_mcp_test "get_context_capsule basic" \
    '{"jsonrpc":"2.0","id":70,"method":"tools/call","params":{"name":"get_context_capsule","arguments":{"query":"Repo"}}}' \
    'Context Capsule'

run_mcp_test "get_context_capsule with token budget" \
    '{"jsonrpc":"2.0","id":71,"method":"tools/call","params":{"name":"get_context_capsule","arguments":{"query":"Repo","max_tokens":2000}}}' \
    'Tokens:'

run_mcp_test "get_context_capsule shows reduction" \
    '{"jsonrpc":"2.0","id":72,"method":"tools/call","params":{"name":"get_context_capsule","arguments":{"query":"Repo","max_tokens":3000}}}' \
    'saved'

run_mcp_test "get_context_capsule json format" \
    '{"jsonrpc":"2.0","id":73,"method":"tools/call","params":{"name":"get_context_capsule","arguments":{"query":"Repo","format":"json"}}}' \
    'reduction_percent'

echo ""
echo -e "${YELLOW}=== Error Handling ===${NC}"

run_mcp_error_test "unknown method" \
    '{"jsonrpc":"2.0","id":70,"method":"unknown/method"}'

run_mcp_error_test "unknown tool" \
    '{"jsonrpc":"2.0","id":71,"method":"tools/call","params":{"name":"nonexistent_tool"}}'

run_mcp_error_test "missing required param" \
    '{"jsonrpc":"2.0","id":72,"method":"tools/call","params":{"name":"search_code","arguments":{}}}'

run_mcp_error_test "get_skeleton empty files" \
    '{"jsonrpc":"2.0","id":73,"method":"tools/call","params":{"name":"get_skeleton","arguments":{"files":[]}}}'

echo ""
echo "========================================"
echo -e "  Results: ${GREEN}$passed passed${NC}, ${RED}$failed failed${NC}"
echo "========================================"

[ $failed -eq 0 ]
