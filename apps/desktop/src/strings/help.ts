// <wtl> project: orca | file: apps/desktop/src/strings/help.ts | author: watchthelight </wtl>
// Help, support, reports, privacy and the intro.

export const SUPPORT_EMAIL = "orca@watchthelight.org";

export const help = {
  // Settings: Help and privacy
  helpTitle: "Help",
  /** Followed by the address, which stands by itself so it can be selected. */
  supportLine: "Questions, problems or ideas: write to",
  copyEmail: "Copy address",
  emailCopied: "Address copied.",
  emailNotCopied: "The address was not copied. It is selected, so Ctrl+C copies it.",
  sendLogs: "Send logs",
  sendLogsLine: "Tell us what went wrong and send Orca's log with it. Review the log before sending.",
  showIntro: "Show the intro again",
  privacyTitle: "Privacy",
  privacyLine: "Orca keeps almost everything on this computer. The policy says exactly what leaves it and when.",
  privacyPolicy: "Privacy policy",
  terms: "Terms of use",
  usage: "Send usage counts",
  usageLine:
    "Once a day at most: how many Pods you had and how long, which services were in them, how well " +
    "they stayed in step, and which features you used. No name, no account, no id. Off unless you " +
    "switch it on.",
  usageSeeWhat: "What the next report holds",
  usageNothing: "Nothing has been counted since the last report.",
  usageOff: "Off. Nothing is counted.",

  // Send logs
  logsTitle: "Send logs",
  logsWhat: "What happened?",
  logsWhatHint: "What you did, what you expected, and what Orca did instead.",
  replyTo: "Your email, if you want an answer (optional)",
  logsIncluded: "What will be sent",
  logsFacts: (version: string, build: string): string =>
    `Orca ${version}, Windows build ${build || "unknown"}, and the end of the log below. Links, codes, ` +
    "email addresses, network addresses and account names were taken out when it was written.",
  logsEmpty: "The log is empty.",
  send: "Send",
  sending: "Sending",
  cancel: "Cancel",
  close: "Close",
  sent: (reference: string): string =>
    reference === ""
      ? "Sent. Thank you."
      : `Sent. Thank you. If you write to us about it, mention ${reference}.`,
  sendFailed: (reason: string): string =>
    `It was not sent: ${reason}. You can try again, or write to ${SUPPORT_EMAIL}.`,

  // Crash report
  crashTitle: "Orca closed unexpectedly",
  crashLine: (when: string): string =>
    `The last time Orca ran, it stopped on its own (${when}). A report helps us find out why.`,
  crashNote: "What were you doing? (optional)",
  crashWithLog: "Include the end of Orca's log",
  crashDetails: "The report",
  dontSend: "Don't send",
  sendReport: "Send report",
};
