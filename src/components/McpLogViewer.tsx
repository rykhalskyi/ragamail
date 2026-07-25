import { useState, useEffect, useMemo } from "react";
import { api } from "@/lib/tauri";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Terminal,
  Search,
  X,
  Trash2,
  ChevronRight,
  ChevronDown,
  RefreshCw,
  AlertCircle,
  CheckCircle2,
} from "lucide-react";
import { cn } from "@/lib/utils";

interface McpLog {
  id: number;
  timestamp: number;
  method: string;
  request: string;
  response: string | null;
  is_error: boolean;
}

type StatusFilter = "all" | "ok" | "error";

export function McpLogViewer() {
  const [logs, setLogs] = useState<McpLog[]>([]);
  const [expandedId, setExpandedId] = useState<number | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<StatusFilter>("all");
  const [clearing, setClearing] = useState(false);

  const fetchLogs = async () => {
    try {
      const data = await api.getMcpLogs();
      setLogs(data);
    } catch (e) {
      console.error("Failed to fetch MCP logs", e);
    }
  };

  useEffect(() => {
    fetchLogs();
    const interval = setInterval(fetchLogs, 1500);
    return () => clearInterval(interval);
  }, []);

  const handleClear = async () => {
    setClearing(true);
    try {
      await api.clearMcpLogs();
      setLogs([]);
      setExpandedId(null);
    } catch (e) {
      console.error("Failed to clear logs", e);
    } finally {
      setClearing(false);
    }
  };

  const filteredLogs = useMemo(() => {
    return logs.filter((log) => {
      const matchesSearch = log.method.toLowerCase().includes(searchQuery.toLowerCase());
      const matchesStatus =
        statusFilter === "all" ||
        (statusFilter === "ok" && !log.is_error) ||
        (statusFilter === "error" && log.is_error);
      return matchesSearch && matchesStatus;
    });
  }, [logs, searchQuery, statusFilter]);

  const formatTimestamp = (ts: number) => {
    const now = Date.now();
    const diff = now - ts;
    const seconds = Math.floor(diff / 1000);
    const minutes = Math.floor(seconds / 60);
    const hours = Math.floor(minutes / 60);

    if (seconds < 60) return `${seconds}s ago`;
    if (minutes < 60) return `${minutes}m ago`;
    if (hours < 24) return `${hours}h ago`;
    return new Date(ts).toLocaleDateString([], { month: "short", day: "numeric" });
  };

  const fullTimestamp = (ts: number) =>
    new Date(ts).toLocaleString([], {
      year: "numeric",
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });

  const parseJson = (str: string | null) => {
    if (!str) return null;
    try {
      return JSON.stringify(JSON.parse(str), null, 2);
    } catch {
      return str;
    }
  };

  const errorCount = logs.filter((l) => l.is_error).length;
  const okCount = logs.length - errorCount;

  return (
    <div className="flex-1 flex flex-col h-full overflow-hidden bg-background">
      {/* Header bar */}
      <div className="border-b border-border bg-card/40 px-5 py-3 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2">
            <Terminal className="w-4 h-4 text-violet-500" />
            <h2 className="text-sm font-semibold">MCP Server Logs</h2>
          </div>
          <div className="flex items-center gap-1.5 text-xs text-muted-foreground bg-muted/60 px-2.5 py-1 rounded-full">
            <CheckCircle2 className="w-3 h-3 text-emerald-500" />
            <span>{okCount} ok</span>
            <span className="text-muted-foreground/40 mx-0.5">·</span>
            <AlertCircle className={cn("w-3 h-3", errorCount > 0 ? "text-rose-500" : "text-muted-foreground/40")} />
            <span className={errorCount > 0 ? "text-rose-500" : ""}>{errorCount} err</span>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <Button
            variant="ghost"
            size="sm"
            onClick={fetchLogs}
            className="h-7 text-xs gap-1.5 text-muted-foreground hover:text-foreground"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refresh
          </Button>
          {logs.length > 0 && (
            <Button
              variant="ghost"
              size="sm"
              onClick={handleClear}
              disabled={clearing}
              className="h-7 text-xs gap-1.5 text-muted-foreground hover:text-destructive"
            >
              <Trash2 className="w-3.5 h-3.5" />
              {clearing ? "Clearing..." : "Clear All"}
            </Button>
          )}
        </div>
      </div>

      {/* Search & filter bar */}
      <div className="border-b border-border bg-card/20 px-4 py-2.5 flex items-center gap-3 shrink-0">
        <div className="relative flex-1 max-w-xs">
          <Search className="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-muted-foreground/60 pointer-events-none" />
          <input
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Filter by method..."
            className="w-full h-8 pl-8 pr-7 text-xs bg-background border border-border/60 rounded-md text-foreground placeholder-muted-foreground/50 outline-none focus:border-violet-500/50 focus:ring-1 focus:ring-violet-500/20 transition-colors"
          />
          {searchQuery && (
            <button
              onClick={() => setSearchQuery("")}
              className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground/50 hover:text-foreground transition-colors"
            >
              <X className="w-3 h-3" />
            </button>
          )}
        </div>

        <div className="flex items-center gap-1 bg-muted/50 p-0.5 rounded-lg border border-border/40">
          {(["all", "ok", "error"] as const).map((f) => (
            <button
              key={f}
              onClick={() => setStatusFilter(f)}
              className={cn(
                "px-3 py-1 text-xs font-medium rounded-md transition-all capitalize",
                statusFilter === f
                  ? "bg-background text-foreground shadow-sm border border-border/60"
                  : "text-muted-foreground hover:text-foreground"
              )}
            >
              {f === "all" && "All"}
              {f === "ok" && "Success"}
              {f === "error" && "Errors"}
            </button>
          ))}
        </div>

        <span className="text-[11px] text-muted-foreground/70 font-mono ml-auto shrink-0">
          {filteredLogs.length} / {logs.length}
        </span>
      </div>

      {/* Log list */}
      <ScrollArea className="flex-1 p-3 bg-card/5">
        {logs.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-20 text-center text-muted-foreground select-none">
            <Terminal className="w-12 h-12 text-muted-foreground/20 mb-3" />
            <p className="font-medium text-sm text-foreground/80">No MCP logs yet</p>
            <p className="text-xs text-muted-foreground/60 max-w-xs mt-1">
              Make requests to the MCP server (e.g. via OpenCode) and they will appear here in real time.
            </p>
          </div>
        ) : filteredLogs.length === 0 ? (
          <div className="flex flex-col items-center justify-center py-20 text-center text-muted-foreground select-none">
            <Search className="w-10 h-10 text-muted-foreground/20 mb-3" />
            <p className="font-medium text-sm text-foreground/80">No matching logs</p>
            <p className="text-xs text-muted-foreground/60 max-w-xs mt-1">
              Try adjusting your search or filter criteria.
            </p>
          </div>
        ) : (
          <div className="space-y-1.5 max-w-4xl">
            {filteredLogs.map((log) => {
              const isExpanded = expandedId === log.id;
              return (
                <div
                  key={log.id}
                  className={cn(
                    "border rounded-lg overflow-hidden bg-card/40 transition-all",
                    log.is_error
                      ? "border-rose-500/20 hover:border-rose-500/30 bg-rose-950/[0.03]"
                      : "border-border/40 hover:border-border/60"
                  )}
                >
                  <button
                    onClick={() => setExpandedId(isExpanded ? null : log.id)}
                    className="w-full px-3.5 py-2.5 flex items-center justify-between text-left hover:bg-muted/30 transition-colors"
                  >
                    <div className="flex items-center gap-2.5 min-w-0 flex-1">
                      {isExpanded ? (
                        <ChevronDown className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                      ) : (
                        <ChevronRight className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                      )}

                      <span
                        className={cn(
                          "text-[10px] uppercase font-bold px-1.5 py-0.5 rounded shrink-0 border",
                          log.is_error
                            ? "bg-rose-500/10 text-rose-500 border-rose-500/20"
                            : "bg-emerald-500/10 text-emerald-500 border-emerald-500/20"
                        )}
                      >
                        {log.is_error ? "ERROR" : "OK"}
                      </span>

                      <span className="text-xs font-mono font-semibold text-foreground truncate">
                        {log.method}
                      </span>
                    </div>

                    <span
                      className="text-[10px] text-muted-foreground font-mono shrink-0 ml-3"
                      title={fullTimestamp(log.timestamp)}
                    >
                      {formatTimestamp(log.timestamp)}
                    </span>
                  </button>

                  {isExpanded && (
                    <div className="border-t border-border/20 px-3.5 py-3 font-mono text-xs space-y-3 select-text bg-black/5">
                      <div>
                        <div className="text-[9px] text-muted-foreground/50 uppercase tracking-wider mb-1.5 font-sans font-semibold flex items-center gap-1.5">
                          <span className="w-1.5 h-1.5 rounded-full bg-violet-500/50" />
                          Request Parameters
                        </div>
                        <pre className="p-2.5 rounded-md bg-muted/30 border border-border/20 text-foreground/90 overflow-x-auto whitespace-pre-wrap break-all leading-relaxed max-h-48">
                          {parseJson(log.request)}
                        </pre>
                      </div>

                      {log.response && (
                        <div>
                          <div className="text-[9px] text-muted-foreground/50 uppercase tracking-wider mb-1.5 font-sans font-semibold flex items-center gap-1.5">
                            <span
                              className={cn(
                                "w-1.5 h-1.5 rounded-full",
                                log.is_error ? "bg-rose-500/50" : "bg-emerald-500/50"
                              )}
                            />
                            Response
                          </div>
                          <pre
                            className={cn(
                              "p-2.5 rounded-md border overflow-x-auto whitespace-pre-wrap break-all leading-relaxed max-h-60",
                              log.is_error
                                ? "bg-rose-950/10 border-rose-900/20 text-rose-300"
                                : "bg-muted/30 border-border/20 text-foreground/90"
                            )}
                          >
                            {parseJson(log.response)}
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
  );
}
