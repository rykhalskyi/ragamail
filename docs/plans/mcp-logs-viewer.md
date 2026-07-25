# MCP Logs Viewer UI

## Summary
Extract MCP logs from `DbPlayground.tsx` into a dedicated, full-screen viewer component accessible from the sidebar.

## Schema
```
mcp_logs(id INTEGER PK, timestamp INTEGER, method TEXT, request TEXT, response TEXT, is_error INTEGER DEFAULT 0)
```

Backend commands already exist: `get_mcp_logs` (last 100 DESC) and `clear_mcp_logs`.

## Files to Modify / Create

### 1. New: `src/components/McpLogViewer.tsx`
Standalone full-height component with:
- Auto-polling every 1.5s
- Search filter (by method name)
- Status filter buttons: All / Success / Error
- Expandable log entries showing formatted request/response JSON
- Clear All button
- Stats bar: OK count / Error count / total
- Empty state handling (no logs / no matches)
- Timestamps: relative ("2m ago") + tooltip with full datetime

### 2. Modify: `src/App.tsx`
- Add `showMcpLogs` state (line ~22, near `showPlayground`)
- Pass `showMcpLogs` and `onShowMcpLogs` to `<Sidebar>`
- Add routing: when `showMcpLogs` is true, render `<McpLogViewer />` instead of the email panel (same pattern as `showPlayground`)

### 3. Modify: `src/components/Sidebar.tsx`
- Add `McpLogViewer`-related props (active state, toggle callback)
- Add a "MCP Logs" nav button below "DB Playground" with a `Terminal` icon
- Active state styling matches the playground pattern

## Implementation Steps

1. Create `McpLogViewer.tsx` with full implementation
2. Add state and routing in `App.tsx`:
   - `const [showMcpLogs, setShowMcpLogs] = useState(false);`
   - Pass to Sidebar: `showMcpLogs` and `onShowMcpLogs={() => setShowMcpLogs(p => !p)}`
   - Render `<McpLogViewer />` when `showMcpLogs` is true
3. Add sidebar button in `Sidebar.tsx`:
   - Props: `showMcpLogs`, `onShowMcpLogs`
   - Button between DB Playground and MCP Server toggle
   - Icon: `Terminal`, active: `bg-violet-500/15 text-violet-400`
