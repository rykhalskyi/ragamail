import { useState, useCallback, useEffect } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api } from "@/lib/tauri";
import { Sidebar } from "@/components/Sidebar";
import { EmailPane } from "@/components/EmailPane";
import { EmailDetail as EmailDetailView } from "@/components/EmailDetail";
import { ComposeWindow } from "@/components/ComposeWindow";
import { LoginScreen } from "@/components/LoginScreen";
import { DbPlayground } from "@/components/DbPlayground";

export default function App() {
  const queryClient = useQueryClient();
  const [userEmail, setUserEmail] = useState<string | null>(null);
  const [authChecked, setAuthChecked] = useState(false);
  const [selectedLabel, setSelectedLabel] = useState("INBOX");
  const [selectedEmailId, setSelectedEmailId] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [composing, setComposing] = useState(false);
  const [replyTo, setReplyTo] = useState<{ to: string; subject: string } | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [showPlayground, setShowPlayground] = useState(false);

  // Check if already authenticated on startup
  useEffect(() => {
    api.getAuthState()
      .then(email => {
        setUserEmail(email);
        setAuthChecked(true);
      })
      .catch(() => setAuthChecked(true));
  }, []);

  // Fetch labels
  const { data: labels = [] } = useQuery({
    queryKey: ["labels"],
    queryFn: api.getLabels,
    enabled: !!userEmail,
    refetchInterval: 60_000,
  });

  // Fetch emails list (with search support)
  const { data: emails = [], isLoading: emailsLoading } = useQuery({
    queryKey: ["emails", selectedLabel, searchQuery],
    queryFn: () =>
      searchQuery.trim()
        ? api.searchEmails(searchQuery)
        : api.getEmails(selectedLabel === "ALL" ? undefined : selectedLabel),
    enabled: !!userEmail,
    placeholderData: [],
  });

  // Fetch selected email detail
  const { data: emailDetail, isLoading: detailLoading } = useQuery({
    queryKey: ["email", selectedEmailId],
    queryFn: () => (selectedEmailId ? api.getEmailDetail(selectedEmailId) : Promise.resolve(null)),
    enabled: !!selectedEmailId && !!userEmail,
  });

  const handleSync = useCallback(async () => {
    setSyncing(true);
    try {
      await api.syncEmails();
      await queryClient.invalidateQueries({ queryKey: ["emails"] });
      await queryClient.invalidateQueries({ queryKey: ["labels"] });
    } catch (e) {
      console.error("Sync failed:", e);
    } finally {
      setSyncing(false);
    }
  }, [queryClient]);

  const handleLogout = useCallback(async () => {
    await api.logout();
    setUserEmail(null);
    setSelectedEmailId(null);
    queryClient.clear();
  }, [queryClient]);

  const handleSearch = useCallback((q: string) => {
    setSearchQuery(q);
    setSelectedEmailId(null);
  }, []);

  const handleSelectLabel = useCallback((label: string) => {
    setSelectedLabel(label);
    setSearchQuery("");
    setSelectedEmailId(null);
  }, []);

  const handleReply = useCallback(() => {
    if (!emailDetail) return;
    setReplyTo({
      to: emailDetail.from_address,
      subject: emailDetail.subject.startsWith("Re:")
        ? emailDetail.subject
        : `Re: ${emailDetail.subject}`,
    });
    setComposing(true);
  }, [emailDetail]);

  // Auto-sync on first load
  useEffect(() => {
    if (userEmail) {
      handleSync();
    }
  }, [userEmail]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!authChecked) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-background">
        <div className="w-6 h-6 border-2 border-primary border-t-transparent rounded-full animate-spin" />
      </div>
    );
  }

  if (!userEmail) {
    return <LoginScreen onSuccess={email => { setUserEmail(email); }} />;
  }

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-background text-foreground dark">
      <Sidebar
        email={userEmail}
        labels={labels}
        selectedLabel={selectedLabel}
        onSelectLabel={(label) => { handleSelectLabel(label); setShowPlayground(false); }}
        onSync={handleSync}
        onCompose={() => { setReplyTo(null); setComposing(true); }}
        onLogout={handleLogout}
        onDbPlayground={() => setShowPlayground(p => !p)}
        dbPlaygroundActive={showPlayground}
        syncing={syncing}
      />

      {showPlayground ? (
        <DbPlayground />
      ) : (
        <>
          <EmailPane
            emails={emails}
            selectedId={selectedEmailId}
            onSelect={setSelectedEmailId}
            onSearch={handleSearch}
            isLoading={emailsLoading}
            label={selectedLabel}
          />

          <EmailDetailView
            email={emailDetail ?? null}
            isLoading={!!selectedEmailId && detailLoading}
            onReply={handleReply}
          />
        </>
      )}

      {composing && (
        <ComposeWindow
          initialTo={replyTo?.to}
          initialSubject={replyTo?.subject}
          onClose={() => { setComposing(false); setReplyTo(null); }}
        />
      )}
    </div>
  );
}
