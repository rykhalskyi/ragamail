import { cn } from "@/lib/utils";
import type { MailLabel } from "@/lib/tauri";
import {
  Inbox,
  Send,
  FileText,
  Trash2,
  Star,
  Tag,
  RefreshCw,
  LogOut,
  ChevronDown,
  ChevronRight,
  AlertCircle,
  Mail,
  Database,
  Cpu,
  Terminal,
} from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";

const SYSTEM_LABEL_ICONS: Record<string, React.ReactNode> = {
  INBOX: <Inbox className="w-4 h-4" />,
  SENT: <Send className="w-4 h-4" />,
  DRAFT: <FileText className="w-4 h-4" />,
  TRASH: <Trash2 className="w-4 h-4" />,
  STARRED: <Star className="w-4 h-4" />,
  SPAM: <AlertCircle className="w-4 h-4" />,
  IMPORTANT: <Mail className="w-4 h-4" />,
};

const SYSTEM_LABEL_ORDER = ["INBOX", "STARRED", "SENT", "DRAFT", "SPAM", "TRASH"];

interface SidebarProps {
  email: string;
  labels: MailLabel[];
  selectedLabel: string;
  onSelectLabel: (label: string) => void;
  onSync: () => void;
  onCompose: () => void;
  onLogout: () => void;
  onDbPlayground: () => void;
  dbPlaygroundActive: boolean;
  showMcpLogs: boolean;
  onShowMcpLogs: () => void;
  syncing: boolean;
  mcpEnabled: boolean;
  onToggleMcp: () => void;
}

export function Sidebar({
  email,
  labels,
  selectedLabel,
  onSelectLabel,
  onSync,
  onCompose,
  onLogout,
  onDbPlayground,
  dbPlaygroundActive,
  showMcpLogs,
  onShowMcpLogs,
  syncing,
  mcpEnabled,
  onToggleMcp,
}: SidebarProps) {
  const [userLabelsOpen, setUserLabelsOpen] = useState(false);

  const systemLabels = SYSTEM_LABEL_ORDER
    .map(id => labels.find(l => l.id === id))
    .filter(Boolean) as MailLabel[];

  const userLabels = labels.filter(l => l.label_type === "user");

  return (
    <aside className="flex flex-col h-full bg-card border-r border-border w-64 shrink-0">
      {/* Header */}
      <div className="px-4 pt-5 pb-4 border-b border-border">
        <div className="flex items-center gap-2.5 mb-4">
          <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-blue-500 to-violet-600 flex items-center justify-center shrink-0">
            <Mail className="w-4 h-4 text-white" />
          </div>
          <div className="min-w-0">
            <p className="text-sm font-semibold text-foreground leading-tight">Ragamail</p>
            <p className="text-xs text-muted-foreground truncate">{email}</p>
          </div>
        </div>

        <Button
          onClick={onCompose}
          className="w-full bg-gradient-to-r from-blue-500 to-violet-600 hover:from-blue-600 hover:to-violet-700 text-white font-medium shadow-md shadow-blue-500/20 transition-all"
        >
          + Compose
        </Button>
      </div>

      {/* Nav */}
      <ScrollArea className="flex-1 py-2">
        <nav className="px-2 space-y-0.5">
          {systemLabels.map(label => (
            <NavItem
              key={label.id}
              icon={SYSTEM_LABEL_ICONS[label.id] ?? <Tag className="w-4 h-4" />}
              label={label.name}
              unread={label.unread_messages}
              isActive={selectedLabel === label.id}
              onClick={() => onSelectLabel(label.id)}
            />
          ))}

          {userLabels.length > 0 && (
            <>
              <div className="pt-3 pb-1 px-2">
                <button
                  onClick={() => setUserLabelsOpen(o => !o)}
                  className="flex items-center gap-1 text-xs font-medium text-muted-foreground uppercase tracking-wider hover:text-foreground transition-colors"
                >
                  {userLabelsOpen ? <ChevronDown className="w-3 h-3" /> : <ChevronRight className="w-3 h-3" />}
                  Labels
                </button>
              </div>
              {userLabelsOpen && userLabels.map(label => (
                <NavItem
                  key={label.id}
                  icon={<Tag className="w-4 h-4" />}
                  label={label.name}
                  unread={label.unread_messages}
                  isActive={selectedLabel === label.id}
                  onClick={() => onSelectLabel(label.id)}
                />
              ))}
            </>
          )}
        </nav>
      </ScrollArea>

      {/* MCP Logs */}
      <div className="px-2 pb-1">
        <button
          onClick={onShowMcpLogs}
          className={cn(
            "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-all group",
            showMcpLogs
              ? "bg-violet-500/15 text-violet-400 font-medium"
              : "text-muted-foreground hover:bg-accent hover:text-foreground"
          )}
        >
          <Terminal className={cn("w-4 h-4 shrink-0 transition-colors", showMcpLogs ? "text-violet-400" : "group-hover:text-foreground")} />
          <span className="flex-1 text-left truncate">MCP Logs</span>
        </button>
      </div>

      {/* DB Playground */}
      <div className="px-2 pb-1">
        <button
          onClick={onDbPlayground}
          className={cn(
            "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-all group",
            dbPlaygroundActive
              ? "bg-violet-500/15 text-violet-400 font-medium"
              : "text-muted-foreground hover:bg-accent hover:text-foreground"
          )}
        >
          <Database className={cn("w-4 h-4 shrink-0 transition-colors", dbPlaygroundActive ? "text-violet-400" : "group-hover:text-foreground")} />
          <span className="flex-1 text-left truncate">DB Playground</span>
        </button>
      </div>

      {/* MCP Server Toggle */}
      <div className="px-2 pb-1">
        <button
          onClick={onToggleMcp}
          className={cn(
            "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-all group",
            mcpEnabled
              ? "bg-emerald-500/10 text-emerald-400 hover:bg-emerald-500/15"
              : "text-muted-foreground hover:bg-accent hover:text-foreground"
          )}
        >
          <Cpu className={cn("w-4 h-4 shrink-0 transition-colors", mcpEnabled ? "text-emerald-400" : "group-hover:text-foreground")} />
          <span className="flex-1 text-left truncate">MCP Server</span>
          <span className={cn(
            "relative flex h-2.5 w-2.5 shrink-0",
          )}>
            {mcpEnabled && (
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-50" />
            )}
            <span className={cn(
              "relative inline-flex rounded-full h-2.5 w-2.5",
              mcpEnabled ? "bg-emerald-500" : "bg-muted-foreground/40"
            )} />
          </span>
        </button>
      </div>

      {/* Footer actions */}
      <div className="border-t border-border p-2 flex gap-1">
        <Button
          variant="ghost"
          size="sm"
          className="flex-1 gap-2 text-muted-foreground hover:text-foreground"
          onClick={onSync}
          disabled={syncing}
        >
          <RefreshCw className={cn("w-4 h-4", syncing && "animate-spin")} />
          {syncing ? "Syncing…" : "Sync"}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          className="gap-2 text-muted-foreground hover:text-destructive"
          onClick={onLogout}
        >
          <LogOut className="w-4 h-4" />
        </Button>
      </div>
    </aside>
  );
}

function NavItem({
  icon,
  label,
  unread,
  isActive,
  onClick,
}: {
  icon: React.ReactNode;
  label: string;
  unread: number;
  isActive: boolean;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className={cn(
        "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-sm transition-all group",
        isActive
          ? "bg-primary/10 text-primary font-medium"
          : "text-muted-foreground hover:bg-accent hover:text-foreground"
      )}
    >
      <span className={cn("shrink-0 transition-colors", isActive ? "text-primary" : "group-hover:text-foreground")}>
        {icon}
      </span>
      <span className="flex-1 text-left truncate">{label}</span>
      {unread > 0 && (
        <span className={cn(
          "text-xs font-semibold px-1.5 py-0.5 rounded-full",
          isActive ? "bg-primary text-primary-foreground" : "bg-muted text-muted-foreground"
        )}>
          {unread > 99 ? "99+" : unread}
        </span>
      )}
    </button>
  );
}
