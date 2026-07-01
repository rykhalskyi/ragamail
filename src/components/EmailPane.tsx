import { ScrollArea } from "@/components/ui/scroll-area";
import { Input } from "@/components/ui/input";
import { EmailListItem } from "@/components/EmailListItem";
import type { EmailHeader } from "@/lib/tauri";
import { Search, Inbox, Loader2 } from "lucide-react";
import { useState, useEffect, useRef } from "react";

interface EmailPaneProps {
  emails: EmailHeader[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onSearch: (query: string) => void;
  isLoading: boolean;
  label: string;
}

export function EmailPane({
  emails,
  selectedId,
  onSelect,
  onSearch,
  isLoading,
  label,
}: EmailPaneProps) {
  const [searchValue, setSearchValue] = useState("");
  const searchTimeout = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    if (searchTimeout.current) clearTimeout(searchTimeout.current);
    searchTimeout.current = setTimeout(() => {
      onSearch(searchValue);
    }, 300);
    return () => {
      if (searchTimeout.current) clearTimeout(searchTimeout.current);
    };
  }, [searchValue, onSearch]);

  const title = label.charAt(0) + label.slice(1).toLowerCase();

  return (
    <div className="flex flex-col h-full border-r border-border bg-background w-80 shrink-0">
      {/* Header */}
      <div className="px-4 pt-4 pb-3 border-b border-border">
        <h2 className="text-base font-semibold text-foreground mb-3">{title}</h2>
        <div className="relative">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-muted-foreground" />
          <Input
            value={searchValue}
            onChange={e => setSearchValue(e.target.value)}
            placeholder="Search emails…"
            className="pl-8 h-8 text-sm bg-muted/50 border-transparent focus:border-border focus:bg-background"
          />
        </div>
      </div>

      {/* List */}
      <ScrollArea className="flex-1">
        {isLoading ? (
          <div className="flex flex-col items-center justify-center h-48 gap-3 text-muted-foreground">
            <Loader2 className="w-6 h-6 animate-spin" />
            <span className="text-sm">Loading emails…</span>
          </div>
        ) : emails.length === 0 ? (
          <div className="flex flex-col items-center justify-center h-48 gap-3 text-muted-foreground">
            <Inbox className="w-8 h-8 opacity-40" />
            <span className="text-sm">
              {searchValue ? "No results found" : "No emails here"}
            </span>
          </div>
        ) : (
          emails.map(email => (
            <EmailListItem
              key={email.id}
              email={email}
              isSelected={selectedId === email.id}
              onClick={() => onSelect(email.id)}
            />
          ))
        )}
      </ScrollArea>

      {/* Footer */}
      <div className="px-4 py-2 border-t border-border">
        <p className="text-xs text-muted-foreground">
          {emails.length} {emails.length === 1 ? "email" : "emails"}
        </p>
      </div>
    </div>
  );
}
