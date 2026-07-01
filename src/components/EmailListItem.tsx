import { formatDistanceToNow } from "@/lib/date";
import { cn } from "@/lib/utils";
import type { EmailHeader } from "@/lib/tauri";

interface EmailListItemProps {
  email: EmailHeader;
  isSelected: boolean;
  onClick: () => void;
}

export function EmailListItem({ email, isSelected, onClick }: EmailListItemProps) {
  const sender = parseSenderName(email.from_address);
  const dateStr = formatDistanceToNow(email.date);
  const isUnread = !email.is_read || email.labels.includes("UNREAD");

  return (
    <button
      onClick={onClick}
      className={cn(
        "w-full text-left px-4 py-3.5 border-b border-border transition-all duration-150 group relative",
        "hover:bg-accent/60",
        isSelected && "bg-primary/10 border-l-2 border-l-primary",
        !isSelected && "border-l-2 border-l-transparent",
      )}
    >
      {/* Unread indicator */}
      {isUnread && (
        <span className="absolute left-1.5 top-1/2 -translate-y-1/2 w-1.5 h-1.5 rounded-full bg-blue-500" />
      )}

      <div className="flex items-start justify-between gap-2 mb-1">
        <span
          className={cn(
            "text-sm truncate flex-1",
            isUnread ? "font-semibold text-foreground" : "font-medium text-muted-foreground"
          )}
        >
          {sender}
        </span>
        <span className="text-xs text-muted-foreground shrink-0 mt-0.5">{dateStr}</span>
      </div>

      <div className={cn(
        "text-sm truncate mb-0.5",
        isUnread ? "font-medium text-foreground" : "text-muted-foreground"
      )}>
        {email.subject || "(No Subject)"}
      </div>

      <div className="text-xs text-muted-foreground/80 truncate">
        {email.snippet}
      </div>
    </button>
  );
}

function parseSenderName(from: string): string {
  // Parse "Name <email>" or just "email"
  const match = from.match(/^"?([^"<]+)"?\s*(?:<[^>]+>)?$/);
  if (match) return match[1].trim();
  return from;
}
