import { ScrollArea } from "@/components/ui/scroll-area";
import { Button } from "@/components/ui/button";
import type { EmailDetail as EmailDetailType } from "@/lib/tauri";
import { formatFullDate } from "@/lib/date";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Paperclip, Reply, Forward, Trash2, Archive, Star, MoreHorizontal, Loader2, Mail } from "lucide-react";

interface EmailDetailProps {
  email: EmailDetailType | null;
  isLoading: boolean;
  onReply: () => void;
}

export function EmailDetail({ email, isLoading, onReply }: EmailDetailProps) {
  if (isLoading) {
    return (
      <div className="flex-1 flex items-center justify-center text-muted-foreground">
        <div className="flex flex-col items-center gap-3">
          <Loader2 className="w-7 h-7 animate-spin" />
          <span className="text-sm">Loading email…</span>
        </div>
      </div>
    );
  }

  if (!email) {
    return (
      <div className="flex-1 flex items-center justify-center text-muted-foreground">
        <div className="flex flex-col items-center gap-4">
          <div className="w-16 h-16 rounded-2xl bg-muted flex items-center justify-center">
            <Mail className="w-8 h-8 opacity-30" />
          </div>
          <div className="text-center">
            <p className="text-sm font-medium">No email selected</p>
            <p className="text-xs text-muted-foreground mt-1">Select an email to read it</p>
          </div>
        </div>
      </div>
    );
  }

  const senderName = parseSenderName(email.from_address);
  const senderEmail = parseSenderEmail(email.from_address);
  const initials = getInitials(senderName);

  return (
    <div className="flex-1 flex flex-col min-w-0 overflow-hidden">
      {/* Toolbar */}
      <div className="flex items-center gap-1 px-6 py-3 border-b border-border shrink-0">
        <Button variant="ghost" size="sm" className="gap-1.5 text-muted-foreground hover:text-foreground" onClick={onReply}>
          <Reply className="w-4 h-4" /> Reply
        </Button>
        <Button variant="ghost" size="sm" className="gap-1.5 text-muted-foreground hover:text-foreground">
          <Forward className="w-4 h-4" /> Forward
        </Button>
        <div className="ml-auto flex items-center gap-1">
          <Button variant="ghost" size="icon" className="w-8 h-8 text-muted-foreground hover:text-foreground">
            <Star className="w-4 h-4" />
          </Button>
          <Button variant="ghost" size="icon" className="w-8 h-8 text-muted-foreground hover:text-foreground">
            <Archive className="w-4 h-4" />
          </Button>
          <Button variant="ghost" size="icon" className="w-8 h-8 text-muted-foreground hover:text-destructive">
            <Trash2 className="w-4 h-4" />
          </Button>
          <Button variant="ghost" size="icon" className="w-8 h-8 text-muted-foreground hover:text-foreground">
            <MoreHorizontal className="w-4 h-4" />
          </Button>
        </div>
      </div>

      <ScrollArea className="flex-1">
        <div className="px-8 py-6 max-w-3xl">
          {/* Subject */}
          <h1 className="text-xl font-bold text-foreground mb-5 leading-tight">
            {email.subject || "(No Subject)"}
          </h1>

          {/* Sender info */}
          <div className="flex items-start gap-3 mb-6">
            <Avatar className="w-10 h-10 shrink-0 mt-0.5">
              <AvatarFallback className="bg-gradient-to-br from-blue-400 to-violet-500 text-white font-semibold text-sm">
                {initials}
              </AvatarFallback>
            </Avatar>
            <div className="flex-1 min-w-0">
              <div className="flex items-baseline gap-2 flex-wrap">
                <span className="font-semibold text-foreground">{senderName}</span>
                <span className="text-xs text-muted-foreground">&lt;{senderEmail}&gt;</span>
              </div>
              <div className="flex items-center gap-4 mt-0.5">
                <span className="text-xs text-muted-foreground">
                  To: {email.to_address}
                </span>
              </div>
            </div>
            <span className="text-xs text-muted-foreground shrink-0 pt-1">
              {formatFullDate(email.date)}
            </span>
          </div>

          {/* Labels */}
          {email.labels.filter(l => !["INBOX", "UNREAD", "CATEGORY_PERSONAL"].includes(l)).length > 0 && (
            <div className="flex gap-1.5 mb-5 flex-wrap">
              {email.labels.filter(l => !["INBOX", "UNREAD", "CATEGORY_PERSONAL"].includes(l)).map(label => (
                <span
                  key={label}
                  className="inline-flex items-center px-2 py-0.5 rounded-full text-xs font-medium bg-blue-500/10 text-blue-600 dark:text-blue-400"
                >
                  {label}
                </span>
              ))}
            </div>
          )}

          {/* Body */}
          <div className="rounded-xl bg-muted/30 border border-border p-6">
            {email.body_html ? (
              <iframe
                srcDoc={`
                  <html>
                  <head>
                    <style>
                      body {
                        font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
                        font-size: 14px;
                        line-height: 1.6;
                        color: #374151;
                        margin: 0;
                        padding: 0;
                        word-break: break-word;
                      }
                      a { color: #3b82f6; }
                      img { max-width: 100%; height: auto; }
                      blockquote {
                        border-left: 3px solid #d1d5db;
                        margin-left: 0;
                        padding-left: 1rem;
                        color: #6b7280;
                      }
                    </style>
                  </head>
                  <body>${email.body_html}</body>
                  </html>
                `}
                className="w-full border-0 min-h-64"
                style={{ minHeight: "300px" }}
                onLoad={(e) => {
                  const iframe = e.target as HTMLIFrameElement;
                  if (iframe.contentWindow) {
                    iframe.style.height =
                      iframe.contentWindow.document.body.scrollHeight + "px";
                  }
                }}
                sandbox="allow-same-origin"
                title="Email body"
              />
            ) : (
              <pre className="text-sm text-foreground/80 whitespace-pre-wrap font-sans leading-relaxed">
                {email.body_text || email.snippet || "(Empty message)"}
              </pre>
            )}
          </div>

          {/* Attachments */}
          {email.attachments.length > 0 && (
            <div className="mt-5">
              <p className="text-xs font-medium text-muted-foreground mb-2 uppercase tracking-wider">
                Attachments ({email.attachments.length})
              </p>
              <div className="flex flex-wrap gap-2">
                {email.attachments.map(att => (
                  <div
                    key={att.id}
                    className="flex items-center gap-2 px-3 py-2 rounded-lg border border-border bg-muted/30 hover:bg-muted/60 transition-colors cursor-pointer"
                  >
                    <Paperclip className="w-3.5 h-3.5 text-muted-foreground shrink-0" />
                    <div>
                      <p className="text-xs font-medium text-foreground truncate max-w-32">{att.filename}</p>
                      <p className="text-xs text-muted-foreground">{formatFileSize(att.size)}</p>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </ScrollArea>
    </div>
  );
}

function parseSenderName(from: string): string {
  const match = from.match(/^"?([^"<]+)"?\s*(?:<[^>]+>)?$/);
  if (match) return match[1].trim();
  return from.split("@")[0];
}

function parseSenderEmail(from: string): string {
  const match = from.match(/<([^>]+)>/);
  if (match) return match[1];
  return from;
}

function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/);
  if (parts.length === 1) return parts[0].substring(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
