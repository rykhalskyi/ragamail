import { useState, useRef } from "react";
import { Button } from "@/components/ui/button";
import { X, Send, Minimize2, Bold, Italic, Link } from "lucide-react";
import { cn } from "@/lib/utils";
import { api } from "@/lib/tauri";

interface ComposeWindowProps {
  initialTo?: string;
  initialSubject?: string;
  initialBody?: string;
  onClose: () => void;
}

export function ComposeWindow({
  initialTo = "",
  initialSubject = "",
  initialBody = "",
  onClose,
}: ComposeWindowProps) {
  const [to, setTo] = useState(initialTo);
  const [subject, setSubject] = useState(initialSubject);
  const [body, setBody] = useState(initialBody);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [minimized, setMinimized] = useState(false);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  const handleSend = async () => {
    if (!to.trim()) {
      setError("Please specify a recipient.");
      return;
    }
    setError(null);
    setSending(true);
    try {
      await api.sendEmail(to, subject || "(No Subject)", body);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setSending(false);
    }
  };

  return (
    <div
      className={cn(
        "fixed bottom-0 right-6 z-50 w-[520px] rounded-t-xl shadow-2xl shadow-black/30 border border-border bg-card flex flex-col transition-all duration-200",
        minimized ? "h-12" : "h-[480px]"
      )}
    >
      {/* Title bar */}
      <div className="flex items-center gap-2 px-4 h-12 bg-muted/50 rounded-t-xl border-b border-border shrink-0">
        <span className="text-sm font-semibold text-foreground flex-1">New Message</span>
        <button
          onClick={() => setMinimized(m => !m)}
          className="p-1.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
        >
          <Minimize2 className="w-3.5 h-3.5" />
        </button>
        <button
          onClick={onClose}
          className="p-1.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {!minimized && (
        <>
          {/* Fields */}
          <div className="border-b border-border">
            <div className="flex items-center px-4 border-b border-border/60">
              <span className="text-xs text-muted-foreground w-10 shrink-0">To</span>
              <input
                type="email"
                value={to}
                onChange={e => setTo(e.target.value)}
                className="flex-1 py-2.5 text-sm bg-transparent outline-none text-foreground placeholder:text-muted-foreground"
                placeholder="recipient@example.com"
              />
            </div>
            <div className="flex items-center px-4">
              <span className="text-xs text-muted-foreground w-10 shrink-0">Subject</span>
              <input
                type="text"
                value={subject}
                onChange={e => setSubject(e.target.value)}
                className="flex-1 py-2.5 text-sm bg-transparent outline-none text-foreground placeholder:text-muted-foreground"
                placeholder="Subject"
              />
            </div>
          </div>

          {/* Body */}
          <textarea
            ref={textareaRef}
            value={body}
            onChange={e => setBody(e.target.value)}
            className="flex-1 px-4 py-3 text-sm bg-transparent outline-none resize-none text-foreground placeholder:text-muted-foreground"
            placeholder="Write your message…"
          />

          {/* Error */}
          {error && (
            <div className="px-4 py-2 text-xs text-destructive bg-destructive/10 border-t border-destructive/20">
              {error}
            </div>
          )}

          {/* Toolbar */}
          <div className="flex items-center gap-2 px-4 py-2.5 border-t border-border shrink-0">
            <Button
              onClick={handleSend}
              disabled={sending || !to.trim()}
              className="gap-2 bg-gradient-to-r from-blue-500 to-violet-600 hover:from-blue-600 hover:to-violet-700 text-white"
              size="sm"
            >
              <Send className="w-3.5 h-3.5" />
              {sending ? "Sending…" : "Send"}
            </Button>
            <div className="h-4 w-px bg-border mx-1" />
            <button className="p-1.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground">
              <Bold className="w-3.5 h-3.5" />
            </button>
            <button className="p-1.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground">
              <Italic className="w-3.5 h-3.5" />
            </button>
            <button className="p-1.5 rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground">
              <Link className="w-3.5 h-3.5" />
            </button>
          </div>
        </>
      )}
    </div>
  );
}
