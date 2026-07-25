import { useState, useEffect, useRef } from "react";
import { api } from "@/lib/tauri";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Database,
  Play,
  Terminal,
  Table,
  Code,
  AlertTriangle,
  Clock,
  Layers,
  Copy,
  Check,
  ChevronRight,
  ChevronDown,
} from "lucide-react";

interface QueryResult {
  type: "query" | "statement";
  columns?: string[];
  rows?: Record<string, any>[];
  affected_rows?: number;
}

interface TableSchema {
  name: string;
  columns: { name: string; type: string; notnull: boolean; pk: boolean }[];
}

export function DbPlayground() {
  const [sql, setSql] = useState("SELECT * FROM emails LIMIT 5;");
  const [loading, setLoading] = useState(false);
  const [result, setResult] = useState<QueryResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [queryTimeMs, setQueryTimeMs] = useState<number | null>(null);
  const [copied, setCopied] = useState(false);
  const [viewMode, setViewMode] = useState<"table" | "json">("table");
  
  // Schema exploration state
  const [tables, setTables] = useState<TableSchema[]>([]);
  const [schemaLoading, setSchemaLoading] = useState(false);
  const [expandedTables, setExpandedTables] = useState<Record<string, boolean>>({});

  const textareaRef = useRef<HTMLTextAreaElement>(null);

  // MCP state
  const [mcpEnabled, setMcpEnabled] = useState(true);
  const [mcpLogs, setMcpLogs] = useState<any[]>([]);
  const [expandedLogId, setExpandedLogId] = useState<number | null>(null);

  // Fetch MCP status and logs
  const fetchMcpState = async () => {
    try {
      const status = await api.getMcpStatus();
      setMcpEnabled(status);
      const logs = await api.getMcpLogs();
      setMcpLogs(logs);
    } catch (e) {
      console.error("Failed to fetch MCP state", e);
    }
  };

  useEffect(() => {
    fetchMcpState();
    // Poll every 1.5s for real-time updates while this panel is open
    const interval = setInterval(fetchMcpState, 1500);
    return () => clearInterval(interval);
  }, []);

  const handleToggleMcp = async () => {
    try {
      await api.setMcpStatus(!mcpEnabled);
      setMcpEnabled(!mcpEnabled);
    } catch (e) {
      console.error("Failed to set MCP status", e);
    }
  };

  const handleClearMcpLogs = async () => {
    try {
      await api.clearMcpLogs();
      setMcpLogs([]);
    } catch (e) {
      console.error("Failed to clear MCP logs", e);
    }
  };

  // Common presets
  const presets = [
    {
      name: "List emails (Recent 10)",
      sql: "SELECT id, subject, from_address, date, is_read FROM emails ORDER BY date DESC LIMIT 10;",
    },
    {
      name: "FTS5 Full-Text Search",
      sql: "SELECT e.id, e.subject, e.from_address, s.rank\nFROM emails e\nJOIN email_search s ON e.id = s.id\nWHERE email_search MATCH 'meeting'\nORDER BY rank LIMIT 10;",
    },
    {
      name: "Count emails by Label",
      sql: "SELECT value as label_name, COUNT(*) as count\nFROM emails,\njson_each(emails.labels_json)\nGROUP BY label_name\nORDER BY count DESC;",
    },
    {
      name: "List attachments",
      sql: "SELECT a.filename, a.mime_type, a.size, e.subject\nFROM attachments a\nJOIN emails e ON a.message_id = e.id\nLIMIT 10;",
    },
    {
      name: "Database Tables",
      sql: "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%';",
    },
    {
      name: "FTS Triggers",
      sql: "SELECT name, tbl_name, sql FROM sqlite_master WHERE type='trigger';",
    },
  ];

  // Fetch schema helper
  const fetchSchema = async () => {
    setSchemaLoading(true);
    try {
      // 1. Get all tables
      const tablesRes = await api.executeRawSql(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name;"
      );
      
      if (tablesRes && tablesRes.rows) {
        const tableSchemas: TableSchema[] = [];
        for (const row of tablesRes.rows) {
          const tableName = row.name;
          // 2. Get info for each table
          const infoRes = await api.executeRawSql(`PRAGMA table_info(${tableName});`);
          if (infoRes && infoRes.rows) {
            const columns = infoRes.rows.map((r: any) => ({
              name: r.name,
              type: r.type,
              notnull: r.notnull === 1,
              pk: r.pk === 1,
            }));
            tableSchemas.push({ name: tableName, columns });
          }
        }
        setTables(tableSchemas);
        // Expand first table by default
        if (tableSchemas.length > 0) {
          setExpandedTables((prev) => ({ ...prev, [tableSchemas[0].name]: true }));
        }
      }
    } catch (e) {
      console.error("Failed to fetch schema", e);
    } finally {
      setSchemaLoading(false);
    }
  };

  useEffect(() => {
    fetchSchema();
  }, []);

  const handleExecute = async (queryToRun: string = sql) => {
    if (!queryToRun.trim()) return;
    setLoading(true);
    setError(null);
    setResult(null);
    const start = performance.now();
    try {
      const res = await api.executeRawSql(queryToRun);
      const end = performance.now();
      setQueryTimeMs(Math.round(end - start));
      setResult(res);
      
      // If we modified database tables, refresh the schema panel
      const upperSql = queryToRun.toUpperCase();
      if (
        upperSql.includes("CREATE") ||
        upperSql.includes("DROP") ||
        upperSql.includes("ALTER") ||
        upperSql.includes("INSERT") ||
        upperSql.includes("DELETE") ||
        upperSql.includes("UPDATE")
      ) {
        fetchSchema();
      }
    } catch (e: any) {
      const end = performance.now();
      setQueryTimeMs(Math.round(end - start));
      setError(e?.toString() || "Unknown error occurred");
    } finally {
      setLoading(false);
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      handleExecute();
    }
  };

  const handleCopy = () => {
    if (result) {
      navigator.clipboard.writeText(JSON.stringify(result, null, 2));
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }
  };

  const toggleTableExpand = (name: string) => {
    setExpandedTables((prev) => ({ ...prev, [name]: !prev[name] }));
  };

  const pastePreset = (presetSql: string) => {
    setSql(presetSql);
    if (textareaRef.current) {
      textareaRef.current.focus();
    }
  };

  return (
    <div className="flex-1 flex h-full overflow-hidden bg-background">
      {/* Schema Browser Side panel */}
      <div className="w-80 border-r border-border flex flex-col h-full bg-card/40">
        <div className="p-4 border-b border-border flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Database className="w-4 h-4 text-violet-500" />
            <h2 className="text-sm font-semibold">Schema Explorer</h2>
          </div>
          <Button
            variant="ghost"
            size="sm"
            onClick={fetchSchema}
            className="text-[10px] text-muted-foreground hover:text-foreground px-1.5 h-6"
            disabled={schemaLoading}
          >
            {schemaLoading ? "Refreshing..." : "Refresh"}
          </Button>
        </div>

        <ScrollArea className="flex-1 p-2">
          {schemaLoading && tables.length === 0 ? (
            <div className="flex items-center justify-center py-8">
              <div className="w-4 h-4 border border-primary border-t-transparent rounded-full animate-spin" />
            </div>
          ) : (
            <div className="space-y-2">
              {tables.map((table) => {
                const isExpanded = !!expandedTables[table.name];
                return (
                  <div
                    key={table.name}
                    className="border border-border/60 rounded-md overflow-hidden bg-card/60 transition-all hover:border-border"
                  >
                    <button
                      onClick={() => toggleTableExpand(table.name)}
                      className="w-full px-3 py-2 flex items-center justify-between text-left hover:bg-muted/40 transition-colors"
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        {isExpanded ? (
                          <ChevronDown className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                        ) : (
                          <ChevronRight className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                        )}
                        <Layers className="w-3.5 h-3.5 text-blue-500 shrink-0" />
                        <span className="text-xs font-medium font-mono truncate">{table.name}</span>
                      </div>
                      <span className="text-[10px] text-muted-foreground bg-muted px-1.5 py-0.5 rounded font-mono">
                        {table.columns.length} col
                      </span>
                    </button>
                    {isExpanded && (
                      <div className="border-t border-border/40 bg-card/20 px-3 py-2 font-mono text-[10px] divide-y divide-border/20">
                        {table.columns.map((col) => (
                          <div key={col.name} className="py-1 flex items-center justify-between">
                            <span className="text-foreground/90 flex items-center gap-1">
                              {col.name}
                              {col.pk && (
                                <span className="text-[8px] bg-amber-500/10 text-amber-500 border border-amber-500/20 px-1 rounded scale-90 origin-left">
                                  PK
                                </span>
                              )}
                            </span>
                            <span className="text-muted-foreground font-light">{col.type.toLowerCase()}</span>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </ScrollArea>
      </div>

      {/* Main Console & Results area */}
      <div className="flex-1 flex flex-col h-full overflow-hidden bg-background">
        {/* Top: Presets bar */}
        <div className="border-b border-border bg-card/20 p-2.5 flex items-center gap-2 overflow-x-auto select-none shrink-0 scrollbar-none">
          <span className="text-[10px] font-semibold text-muted-foreground uppercase tracking-wider shrink-0 px-1.5">
            Presets:
          </span>
          {presets.map((preset) => (
            <button
              key={preset.name}
              onClick={() => pastePreset(preset.sql)}
              className="text-xs px-2.5 py-1 rounded-full bg-muted/60 border border-border/80 text-muted-foreground hover:text-foreground hover:bg-muted transition-colors shrink-0 font-medium"
            >
              {preset.name}
            </button>
          ))}
        </div>

        {/* Editor Area */}
        <div className="relative border-b border-border h-48 flex flex-col shrink-0">
          <div className="flex items-center justify-between px-4 py-2 bg-card/30 border-b border-border/50 text-xs text-muted-foreground">
            <div className="flex items-center gap-1.5">
              <Terminal className="w-3.5 h-3.5 text-violet-500" />
              <span>SQL Editor</span>
              <span className="text-[10px] text-muted-foreground/60">(Ctrl+Enter to run)</span>
            </div>
            <div className="flex items-center gap-2">
              <Button
                size="sm"
                onClick={() => setSql("")}
                variant="ghost"
                className="h-7 text-xs text-muted-foreground hover:text-foreground"
              >
                Clear
              </Button>
              <Button
                size="sm"
                onClick={() => handleExecute()}
                disabled={loading}
                className="h-7 gap-1 px-3 bg-gradient-to-r from-violet-600 to-indigo-600 hover:from-violet-700 hover:to-indigo-700 text-white font-medium shadow-md shadow-violet-500/10"
              >
                <Play className="w-3 h-3 fill-current" />
                Run
              </Button>
            </div>
          </div>
          <textarea
            ref={textareaRef}
            value={sql}
            onChange={(e) => setSql(e.target.value)}
            onKeyDown={handleKeyDown}
            className="flex-1 w-full p-4 font-mono text-sm bg-card/10 text-foreground resize-none border-none outline-none focus:ring-0 focus:outline-none placeholder-muted-foreground/40 leading-relaxed"
            placeholder="Write your SQLite query here... e.g. SELECT * FROM emails;"
          />
        </div>

        {/* Results Area */}
        <div className="flex-1 flex flex-col overflow-hidden bg-card/5">
          {/* Results header */}
          <div className="px-4 py-2 border-b border-border bg-card/40 flex items-center justify-between text-xs shrink-0 select-none">
            <div className="flex items-center gap-4 text-muted-foreground">
              <span className="font-semibold text-foreground flex items-center gap-1">
                Results
              </span>
              {queryTimeMs !== null && (
                <span className="flex items-center gap-1 text-[11px]">
                  <Clock className="w-3 h-3 text-muted-foreground/60" />
                  {queryTimeMs}ms
                </span>
              )}
              {result && result.type === "query" && result.rows && (
                <span className="text-[11px] font-medium bg-muted px-2 py-0.5 rounded text-muted-foreground">
                  {result.rows.length} rows
                </span>
              )}
              {result && result.type === "statement" && (
                <span className="text-[11px] font-medium bg-emerald-500/10 text-emerald-500 border border-emerald-500/20 px-2 py-0.5 rounded">
                  Success
                </span>
              )}
            </div>

            {result && (
              <div className="flex items-center gap-1.5">
                <div className="bg-muted p-0.5 rounded flex border border-border">
                  <button
                    onClick={() => setViewMode("table")}
                    className={`p-1 rounded transition-colors ${
                      viewMode === "table"
                        ? "bg-background text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground"
                    }`}
                    title="View as Table"
                  >
                    <Table className="w-3.5 h-3.5" />
                  </button>
                  <button
                    onClick={() => setViewMode("json")}
                    className={`p-1 rounded transition-colors ${
                      viewMode === "json"
                        ? "bg-background text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground"
                    }`}
                    title="View as JSON"
                  >
                    <Code className="w-3.5 h-3.5" />
                  </button>
                </div>

                <Button
                  size="sm"
                  onClick={handleCopy}
                  variant="outline"
                  className="h-7 text-xs gap-1 border-border/80 text-muted-foreground hover:text-foreground hover:bg-muted"
                >
                  {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
                  Copy JSON
                </Button>
              </div>
            )}
          </div>

          {/* Results panel container */}
          <div className="flex-1 relative overflow-hidden flex flex-col">
            {loading && (
              <div className="absolute inset-0 bg-background/60 backdrop-blur-[1px] flex flex-col gap-2 items-center justify-center z-10 animate-fade-in">
                <div className="w-6 h-6 border-2 border-violet-500 border-t-transparent rounded-full animate-spin" />
                <span className="text-xs text-muted-foreground font-medium">Executing query...</span>
              </div>
            )}

            {error && (
              <div className="m-4 p-4 rounded-lg bg-destructive/15 border border-destructive/30 text-destructive text-sm flex items-start gap-3 max-w-4xl shadow-lg">
                <AlertTriangle className="w-5 h-5 shrink-0 mt-0.5" />
                <div className="space-y-1">
                  <p className="font-semibold">Query execution failed</p>
                  <pre className="font-mono text-xs whitespace-pre-wrap leading-relaxed opacity-95">
                    {error}
                  </pre>
                </div>
              </div>
            )}

            {!loading && !error && !result && (
              <div className="flex-1 flex flex-col items-center justify-center text-muted-foreground p-8 text-center select-none">
                <Terminal className="w-12 h-12 text-muted-foreground/30 mb-3" />
                <p className="font-medium text-sm text-foreground/80">No query executed yet</p>
                <p className="text-xs text-muted-foreground max-w-sm mt-1">
                  Write SQL above or pick one of the presets and click "Run" to query the database.
                </p>
              </div>
            )}

            {!loading && !error && result && (
              <div className="flex-1 flex flex-col overflow-hidden">
                {viewMode === "json" ? (
                  <ScrollArea className="flex-1 p-4 font-mono text-xs bg-card/20 selection:bg-violet-500/25 select-text">
                    <pre className="text-foreground/90 whitespace-pre-wrap leading-relaxed">
                      {JSON.stringify(result, null, 2)}
                    </pre>
                  </ScrollArea>
                ) : (
                  <div className="flex-1 overflow-auto select-text selection:bg-violet-500/25">
                    {result.type === "statement" ? (
                      <div className="p-8 text-center flex flex-col items-center justify-center select-none">
                        <div className="w-12 h-12 rounded-full bg-emerald-500/10 text-emerald-500 flex items-center justify-center mb-3">
                          <Check className="w-6 h-6" />
                        </div>
                        <p className="font-semibold text-sm text-foreground/95">Statement executed successfully</p>
                        <p className="text-xs text-muted-foreground mt-1">
                          Affected rows: <span className="font-mono font-bold text-foreground bg-muted px-1.5 py-0.5 rounded">{result.affected_rows}</span>
                        </p>
                      </div>
                    ) : result.rows && result.rows.length === 0 ? (
                      <div className="p-8 text-center flex flex-col items-center justify-center text-muted-foreground select-none">
                        <Table className="w-12 h-12 text-muted-foreground/30 mb-3" />
                        <p className="font-medium text-sm text-foreground/80">Query returned empty result set</p>
                        <p className="text-xs text-muted-foreground mt-1">
                          The query completed successfully but no rows matched the search criteria.
                        </p>
                      </div>
                    ) : (
                      <table className="w-full border-collapse text-left text-xs font-mono">
                        <thead className="bg-card/80 border-b border-border/80 sticky top-0 z-[5] shadow-[0_1px_0_0_rgba(0,0,0,0.1)] backdrop-blur-sm select-none">
                          <tr>
                            {result.columns?.map((col) => (
                              <th
                                key={col}
                                className="px-4 py-2.5 font-bold text-foreground/90 tracking-wide uppercase text-[10px] border-r border-border/40 last:border-r-0"
                              >
                                {col}
                              </th>
                            ))}
                          </tr>
                        </thead>
                        <tbody className="divide-y divide-border/30 bg-card/10">
                          {result.rows?.map((row, rIdx) => (
                            <tr
                              key={rIdx}
                              className="hover:bg-muted/30 transition-colors group"
                            >
                              {result.columns?.map((col) => {
                                const val = row[col];
                                let displayVal = "";
                                let cellStyle = "text-foreground/90";

                                if (val === null) {
                                  displayVal = "NULL";
                                  cellStyle = "text-muted-foreground/40 italic font-light";
                                } else if (typeof val === "object") {
                                  displayVal = JSON.stringify(val);
                                  cellStyle = "text-blue-400 font-light truncate max-w-xs";
                                } else if (typeof val === "boolean") {
                                  displayVal = val ? "true" : "false";
                                  cellStyle = val ? "text-emerald-500 font-bold" : "text-amber-500 font-bold";
                                } else if (typeof val === "number") {
                                  displayVal = val.toString();
                                  cellStyle = "text-amber-400 font-medium";
                                } else {
                                  displayVal = val.toString();
                                }

                                return (
                                  <td
                                    key={col}
                                    className={`px-4 py-2 border-r border-border/20 last:border-r-0 max-w-sm truncate whitespace-nowrap align-top ${cellStyle}`}
                                    title={displayVal}
                                  >
                                    {displayVal}
                                  </td>
                                );
                              })}
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    )}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Right Column: MCP Server Control & Log Panel */}
      <div className="w-[420px] border-l border-border flex flex-col h-full bg-card/20 shrink-0">
        <div className="p-4 border-b border-border flex items-center justify-between">
          <div className="flex items-center gap-2">
            <div className={`w-2.5 h-2.5 rounded-full ${mcpEnabled ? "bg-emerald-500 animate-pulse" : "bg-rose-500"}`} />
            <h2 className="text-sm font-semibold">MCP Server Control</h2>
          </div>
          <Button
            variant={mcpEnabled ? "destructive" : "default"}
            size="sm"
            onClick={handleToggleMcp}
            className={`h-7 px-3 text-xs font-semibold rounded-md shadow ${
              mcpEnabled 
                ? "bg-rose-600 hover:bg-rose-700 text-white" 
                : "bg-emerald-600 hover:bg-emerald-700 text-white"
            }`}
          >
            {mcpEnabled ? "Turn Off" : "Turn On"}
          </Button>
        </div>

        <div className="p-4 border-b border-border bg-card/10 text-xs space-y-1.5 text-muted-foreground select-none">
          <div className="flex items-center justify-between">
            <span>Server Protocol:</span>
            <span className="font-mono text-foreground font-semibold">stdio</span>
          </div>
          <div className="flex items-center justify-between">
            <span>Executable Command:</span>
            <span className="font-mono text-[10px] text-foreground bg-muted px-1.5 py-0.5 rounded truncate max-w-[240px]" title="cargo run -p ragamail-mcp --manifest-path Cargo.toml">
              cargo run -p ragamail-mcp ...
            </span>
          </div>
          <p className="text-[10px] text-muted-foreground/60 leading-normal pt-1.5 border-t border-border/20">
            {mcpEnabled 
              ? "OpenCode or other MCP clients can now connect to search emails, get email details, and run SQL queries."
              : "All MCP tool requests will be rejected with an error while the server is disabled."}
          </p>
        </div>

        <div className="p-4 border-b border-border/60 flex items-center justify-between select-none">
          <span className="text-xs font-semibold flex items-center gap-1.5 text-muted-foreground">
            <Terminal className="w-3.5 h-3.5" />
            Request Logs ({mcpLogs.length})
          </span>
          {mcpLogs.length > 0 && (
            <Button
              variant="ghost"
              size="sm"
              onClick={handleClearMcpLogs}
              className="text-[10px] text-muted-foreground hover:text-foreground h-6 px-2"
            >
              Clear Logs
            </Button>
          )}
        </div>

        <ScrollArea className="flex-1 p-2 bg-card/5">
          {mcpLogs.length === 0 ? (
            <div className="flex flex-col items-center justify-center py-12 text-center text-muted-foreground select-none">
              <Clock className="w-8 h-8 opacity-20 mb-2" />
              <p className="text-xs font-medium">No logs yet</p>
              <p className="text-[10px] text-muted-foreground/60 max-w-[240px] mt-0.5">
                Interact with the server via your MCP client (e.g. OpenCode) to see logs here.
              </p>
            </div>
          ) : (
            <div className="space-y-1.5">
              {mcpLogs.map((log) => {
                const isExpanded = expandedLogId === log.id;
                const formattedTime = new Date(log.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
                
                // Parse params and responses if possible
                let parsedRequest = log.request;
                try { parsedRequest = JSON.stringify(JSON.parse(log.request), null, 2); } catch (_) {}
                
                let parsedResponse = log.response;
                try { parsedResponse = JSON.stringify(JSON.parse(log.response), null, 2); } catch (_) {}

                return (
                  <div
                    key={log.id}
                    className={`border border-border/40 rounded-md overflow-hidden bg-card/40 transition-all ${
                      log.is_error ? "hover:border-rose-500/30 bg-rose-950/5" : "hover:border-border"
                    }`}
                  >
                    <button
                      onClick={() => setExpandedLogId(isExpanded ? null : log.id)}
                      className="w-full p-2 flex items-center justify-between text-left hover:bg-muted/40 transition-colors"
                    >
                      <div className="flex items-center gap-2 min-w-0 flex-1">
                        {isExpanded ? (
                          <ChevronDown className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                        ) : (
                          <ChevronRight className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                        )}
                        <span className={`text-[10px] uppercase font-bold px-1.5 py-0.5 rounded shrink-0 ${
                          log.is_error 
                            ? "bg-rose-500/10 text-rose-500 border border-rose-500/20" 
                            : "bg-emerald-500/10 text-emerald-500 border border-emerald-500/20"
                        }`}>
                          {log.is_error ? "ERROR" : "OK"}
                        </span>
                        <span className="text-xs font-mono font-semibold text-foreground truncate">{log.method}</span>
                      </div>
                      <span className="text-[10px] text-muted-foreground font-mono shrink-0 ml-2">
                        {formattedTime}
                      </span>
                    </button>
                    {isExpanded && (
                      <div className="border-t border-border/20 bg-black/10 px-2.5 py-2 font-mono text-[10px] space-y-2 select-text selection:bg-violet-500/20">
                        <div>
                          <div className="text-muted-foreground/60 text-[9px] uppercase tracking-wider mb-1 font-sans font-semibold">Request parameters:</div>
                          <pre className="p-1.5 rounded bg-muted/40 text-foreground/90 overflow-x-auto whitespace-pre-wrap break-all leading-normal max-h-40">
                            {parsedRequest}
                          </pre>
                        </div>
                        {log.response && (
                          <div>
                            <div className="text-muted-foreground/60 text-[9px] uppercase tracking-wider mb-1 font-sans font-semibold">Response content:</div>
                            <pre className={`p-1.5 rounded text-foreground/90 overflow-x-auto whitespace-pre-wrap break-all leading-normal max-h-60 ${
                              log.is_error ? "bg-rose-950/20 border border-rose-900/20 text-rose-300" : "bg-muted/40"
                            }`}>
                              {parsedResponse}
                            </pre>
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </ScrollArea>
      </div>
    </div>
  );
}
