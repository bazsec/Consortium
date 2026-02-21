import React from 'react';
import { motion } from 'framer-motion';
import { BookOpen, Copy, Globe, Image as ImageIcon, Pencil } from 'lucide-react';
import ReactMarkdown from 'react-markdown';
import { Prism as SyntaxHighlighter } from 'react-syntax-highlighter';
import { vscDarkPlus } from 'react-syntax-highlighter/dist/esm/styles/prism';
import { cn } from '../utils';
import { Message } from '../store/useStore';
import { BOT_METADATA, getBotDisplayName } from '../services/chatUtils';

export const UserIcon = ({ name }: { name?: string }) => {
    return (
        <div className="w-full h-full rounded-full bg-blue-600 flex items-center justify-center p-1">
            <img src="./user.svg" alt={name || 'User'} className="w-full h-full object-cover" />
        </div>
    );
};

export interface ChatMessageProps {
    message: Message;
    userName: string;
    isEditing: boolean;
    editContent: string;
    setEditContent: (val: string) => void;
    handleCancelEdit: () => void;
    handleSaveEdit: () => void;
    handleStartEdit: (message: Message) => void;
    setViewingImage: (url: string) => void;
    showNotification: (msg: string, type: 'success' | 'info') => void;
}

export const ChatMessageComponent: React.FC<ChatMessageProps> = ({
    message,
    userName,
    isEditing,
    editContent,
    setEditContent,
    handleCancelEdit,
    handleSaveEdit,
    handleStartEdit,
    setViewingImage,
    showNotification,
}) => {
    const isUser = message.role === 'user';
    const bot = BOT_METADATA.find(b => b.id === message.model);

    return (
        <motion.div
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            className={cn(
                "flex gap-4 w-full px-4 group",
                isUser ? "flex-row-reverse" : "flex-row"
            )}
        >
            {/* Avatar */}
            <div className={cn(
                "w-10 h-10 rounded-full flex items-center justify-center flex-shrink-0 shadow-lg border-2",
                isUser
                    ? "bg-blue-600 border-blue-600"
                    : "bg-gray-700 dark:bg-gray-800 border-gray-600 dark:border-gray-700 p-1"
            )}>
                {isUser ? (
                    <UserIcon name={userName} />
                ) : (
                    <img src={bot?.icon} alt={bot?.displayName} className="w-full h-full object-cover" />
                )}
            </div>

            {/* Message Content */}
            <div className={cn(
                "flex flex-col max-w-[80%] min-w-0",
                isUser ? "items-end" : "items-start"
            )}>
                <div className="flex items-center gap-2 mb-1 px-1">
                    {isUser ? (
                        <>
                            <span className="text-xs text-gray-400 dark:text-gray-500">
                                {new Date(message.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                            </span>
                            <span className="text-sm font-medium text-gray-700 dark:text-gray-300">
                                {userName}
                            </span>
                        </>
                    ) : (
                        <>
                            <span className="text-sm font-medium text-gray-700 dark:text-gray-300">
                                {bot?.displayName || getBotDisplayName(message.model)}
                            </span>
                            <span className="text-xs text-gray-400 dark:text-gray-500">
                                {new Date(message.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                            </span>
                        </>
                    )}
                    {message.webSearchQuery && (
                        <span className="group/tooltip relative text-xs px-1.5 py-0.5 bg-gray-500/10 text-gray-600 dark:text-gray-300 rounded border border-gray-500/20 flex items-center gap-1 cursor-help">
                            <Globe size={10} className="shrink-0" />
                            Web Search

                            {/* Custom Tooltip */}
                            <span className="absolute bottom-full left-1/2 -translate-x-1/2 mb-2 hidden group-hover/tooltip:block w-max max-w-[300px] z-50 pointer-events-none">
                                <span className="block bg-gray-900 text-white text-xs rounded p-2 shadow-lg break-words whitespace-normal border border-gray-700">
                                    {message.webSearchQuery}
                                </span>
                                {/* Arrow */}
                                <span className="absolute top-full left-1/2 -translate-x-1/2 -mt-1 border-4 border-transparent border-t-gray-900"></span>
                            </span>
                        </span>
                    )}
                    {message.isLoreUpdate && (
                        <span className="text-xs px-1.5 py-0.5 bg-purple-500/10 text-purple-600 dark:text-purple-400 rounded border border-purple-500/20 flex items-center gap-1">
                            <BookOpen size={10} />
                            Lore Update
                        </span>
                    )}
                    {message.usedStabilityAI && (
                        <span className="text-xs px-1.5 py-0.5 bg-pink-500/10 text-pink-600 dark:text-pink-400 rounded border border-pink-500/20 flex items-center gap-1">
                            <ImageIcon size={10} />
                            Stability AI
                        </span>
                    )}
                </div>

                <div className={cn(
                    "rounded-2xl p-4 shadow-sm relative group/bubble overflow-hidden max-w-full",
                    isUser
                        ? "bg-blue-600 text-white rounded-tr-none"
                        : message.isLoreUpdate
                            ? "bg-purple-50 dark:bg-purple-900/10 border border-purple-200 dark:border-purple-500/20 text-gray-800 dark:text-gray-200 rounded-tl-none"
                            : "bg-gray-100 dark:bg-gray-800 border border-gray-200 dark:border-gray-700 text-gray-800 dark:text-gray-200 rounded-tl-none"
                )}>
                    {message.imageUrl && (
                        <div className="mb-3 rounded-lg overflow-hidden border border-gray-200 dark:border-gray-700/50 bg-gray-100 dark:bg-gray-900/50">
                            <img
                                src={message.imageUrl}
                                alt="Uploaded content"
                                className="max-w-full h-auto max-h-80 object-contain cursor-zoom-in hover:opacity-95 transition-opacity"
                                onClick={() => setViewingImage(message.imageUrl!)}
                            />
                        </div>
                    )}

                    {isEditing ? (
                        <div className="w-full min-w-[300px]">
                            <textarea
                                value={editContent}
                                onChange={(e) => setEditContent(e.target.value)}
                                className="w-full bg-gray-100 dark:bg-gray-900 text-gray-900 dark:text-white p-2 rounded border border-gray-300 dark:border-gray-600 focus:outline-none focus:border-blue-500 min-h-[100px] text-sm"
                                autoFocus
                            />
                            <div className="flex justify-end gap-2 mt-2">
                                <button
                                    onClick={handleCancelEdit}
                                    className="px-2 py-1 text-xs text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-200"
                                >
                                    Cancel
                                </button>
                                <button
                                    onClick={handleSaveEdit}
                                    className="px-2 py-1 text-xs bg-blue-600 text-white rounded hover:bg-blue-500"
                                >
                                    Save
                                </button>
                            </div>
                        </div>
                    ) : (
                        <div className={cn("prose dark:prose-invert w-full max-w-none text-sm leading-relaxed break-words overflow-x-auto", isUser && "prose-invert")}>
                            <ReactMarkdown
                                components={{
                                    table({ children }) {
                                        return (
                                            <div className="overflow-x-auto my-4 border border-gray-200 dark:border-gray-700 rounded-lg">
                                                <table className="min-w-full divide-y divide-gray-200 dark:divide-gray-700">
                                                    {children}
                                                </table>
                                            </div>
                                        );
                                    },
                                    code({ node, inline, className, children, ...props }: any) {
                                        const match = /language-(\w+)/.exec(className || '');
                                        return !inline && match ? (
                                            <div className="relative group/code my-4 rounded-lg overflow-hidden border border-gray-700/50 bg-[#1e1e1e]">
                                                <div className="flex items-center justify-between px-3 py-1.5 bg-[#252526] border-b border-gray-700/50">
                                                    <span className="text-xs text-gray-400 font-mono">{match[1]}</span>
                                                    <button
                                                        onClick={() => {
                                                            navigator.clipboard.writeText(String(children).replace(/\n$/, ''));
                                                            showNotification('Code copied to clipboard', 'success');
                                                        }}
                                                        className="p-1 hover:bg-gray-700 rounded text-gray-400 hover:text-white transition-colors"
                                                        title="Copy code"
                                                    >
                                                        <Copy size={12} />
                                                    </button>
                                                </div>
                                                <SyntaxHighlighter
                                                    style={vscDarkPlus as any}
                                                    language={match[1]}
                                                    PreTag="div"
                                                    customStyle={{ margin: 0, padding: '1rem', background: 'transparent' }}
                                                    showLineNumbers={true}
                                                    lineNumberStyle={{ minWidth: '2em', paddingRight: '1em', color: '#6b7280', textAlign: 'right', userSelect: 'none' }}
                                                    {...props}
                                                >
                                                    {String(children).replace(/\n$/, '')}
                                                </SyntaxHighlighter>
                                            </div>
                                        ) : (
                                            <code className={cn(
                                                "px-1.5 py-0.5 rounded font-mono text-sm break-words",
                                                isUser ? "bg-blue-700 text-white" : "bg-gray-100 dark:bg-gray-700 text-gray-800 dark:text-gray-200"
                                            )} {...props}>
                                                {children}
                                            </code>
                                        );
                                    }
                                }}
                            >
                                {message.content}
                            </ReactMarkdown>
                        </div>
                    )}

                    {/* Message Actions */}
                    {!isEditing && (
                        <div className={cn(
                            "absolute top-2 right-2 flex items-center gap-1 opacity-0 group-hover/bubble:opacity-100 transition-opacity",
                            isUser ? "text-blue-100" : "text-gray-400"
                        )}>
                            <button
                                onClick={() => {
                                    navigator.clipboard.writeText(message.content);
                                    showNotification('Message copied to clipboard', 'success');
                                }}
                                className="p-1 hover:bg-black/10 rounded transition-colors"
                                title="Copy"
                            >
                                <Copy size={12} />
                            </button>
                            {isUser && (
                                <button
                                    onClick={() => handleStartEdit(message)}
                                    className="p-1 hover:bg-black/10 rounded transition-colors"
                                    title="Edit"
                                >
                                    <Pencil size={12} />
                                </button>
                            )}
                        </div>
                    )}
                </div>
            </div>
        </motion.div>
    );
};
