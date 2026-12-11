import ReactMarkdown from "react-markdown";
import rehypeSanitize from "rehype-sanitize";

export function SafeMarkdown({ markdown }: { markdown: string }) {
  return (
    <div className="markdown-body">
      <ReactMarkdown rehypePlugins={[rehypeSanitize]}>
        {markdown || ""}
      </ReactMarkdown>
    </div>
  );
}
