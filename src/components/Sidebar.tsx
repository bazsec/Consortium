import React from 'react';
import {
    MessageSquare,
    Settings,
    Pin,
    Trash2,
    Edit2
} from 'lucide-react';
import { useStore, Chat } from '../store/useStore';
import { cn } from '../utils';

export const Sidebar: React.FC = () => {
    const {
        chats,
        currentChatId,
        createChat,
        selectChat,
        deleteChat,
        togglePinChat,
        setSettingsOpen,
        updateChat,
        isSidebarOpen
    } = useStore();

    const [editingId, setEditingId] = React.useState<string | null>(null);
    const [editTitle, setEditTitle] = React.useState('');

    const handleStartEdit = (chat: Chat, e: React.MouseEvent) => {
        e.stopPropagation();
        setEditingId(chat.id);
        setEditTitle(chat.title);
    };

    const handleSaveEdit = (e: React.FormEvent) => {
        e.preventDefault();
        if (editingId) {
            updateChat(editingId, { title: editTitle });
            setEditingId(null);
        }
    };

    const sortedChats = [...chats].sort((a, b) => {
        if (a.pinned && !b.pinned) return -1;
        if (!a.pinned && b.pinned) return 1;
        return b.updatedAt - a.updatedAt;
    });

    return (
        <div className={cn(
            "h-screen bg-gray-100 dark:bg-gray-950 border-r border-gray-200 dark:border-gray-800 flex flex-col flex-shrink-0 transition-[width] duration-300 overflow-hidden",
            isSidebarOpen ? "w-80" : "w-0 border-r-0"
        )}>
            {/* Header */}
            <div className="p-4 border-b border-gray-200 dark:border-gray-800 space-y-4 drag-region w-80">
                <div className="flex flex-col items-center gap-1 px-2 py-2">
                    <div className="w-16 h-16 flex items-center justify-center">
                        <img src="./consortium.svg" alt="Consortium" className="w-full h-full object-cover" />
                    </div>
                    <h1 className="text-2xl font-bold bg-gradient-to-r from-blue-600 to-purple-600 dark:from-blue-400 dark:to-purple-400 bg-clip-text text-transparent">
                        Consortium
                    </h1>
                </div>

                <button
                    onClick={createChat}
                    className="w-full flex items-center justify-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-700 text-white rounded-lg transition-colors font-medium no-drag shadow-md hover:shadow-lg"
                >
                    <MessageSquare size={18} />
                    Start New Chat
                </button>
            </div>

            {/* Chat List */}
            <div className="flex-1 overflow-y-auto p-2 space-y-1 w-80">
                {sortedChats.map((chat, index) => {
                    // Check if we need to show divider (transition from pinned to unpinned)
                    const showDivider = index > 0 && sortedChats[index - 1].pinned && !chat.pinned;

                    return (
                        <React.Fragment key={chat.id}>
                            {showDivider && (
                                <div className="py-2 px-3">
                                    <div className="border-t border-gray-300 dark:border-gray-700"></div>
                                </div>
                            )}
                            <div
                                onClick={() => selectChat(chat.id)}
                                className={cn(
                                    "group relative flex items-center gap-3 px-3 py-3 rounded-lg cursor-pointer transition-colors",
                                    currentChatId === chat.id
                                        ? "bg-white dark:bg-gray-800 text-blue-600 dark:text-white shadow-sm border border-gray-200 dark:border-gray-700"
                                        : "text-gray-600 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-900 hover:text-gray-900 dark:hover:text-gray-200"
                                )}
                            >
                                <MessageSquare size={18} className={cn(chat.pinned && "text-blue-500 dark:text-blue-400")} />

                                {editingId === chat.id ? (
                                    <form onSubmit={handleSaveEdit} className="flex-1">
                                        <input
                                            autoFocus
                                            type="text"
                                            value={editTitle}
                                            onChange={(e) => setEditTitle(e.target.value)}
                                            onBlur={() => setEditingId(null)}
                                            onClick={(e) => e.stopPropagation()}
                                            className="w-full bg-white dark:bg-gray-950 text-gray-900 dark:text-white px-1 py-0.5 rounded border border-blue-500 focus:outline-none text-sm"
                                        />
                                    </form>
                                ) : (
                                    <div className="flex-1 min-w-0 overflow-hidden">
                                        <span className="truncate text-sm font-medium block pr-20">
                                            {chat.title}
                                        </span>
                                    </div>
                                )}

                                {/* Custom tooltip - outside overflow container */}
                                {editingId !== chat.id && (
                                    <span className="absolute top-full mt-2 right-0 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                        {chat.title}
                                    </span>
                                )}

                                {/* Hover Actions */}
                                <div className={cn(
                                    "absolute right-2 flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity",
                                    editingId === chat.id && "hidden"
                                )}>
                                    <button
                                        onClick={(e) => {
                                            e.stopPropagation();
                                            togglePinChat(chat.id);
                                        }}
                                        className="p-1 hover:bg-gray-300 dark:hover:bg-gray-700 rounded text-gray-500 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white"
                                        title={chat.pinned ? "Unpin" : "Pin"}
                                    >
                                        <Pin size={14} className={cn(chat.pinned && "fill-current")} />
                                    </button>
                                    <button
                                        onClick={(e) => handleStartEdit(chat, e)}
                                        className="p-1 hover:bg-gray-300 dark:hover:bg-gray-700 rounded text-gray-500 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white"
                                        title="Rename"
                                    >
                                        <Edit2 size={14} />
                                    </button>
                                    <button
                                        onClick={(e) => {
                                            e.stopPropagation();
                                            deleteChat(chat.id);
                                        }}
                                        className="p-1 hover:bg-gray-300 dark:hover:bg-gray-700 rounded text-gray-500 dark:text-gray-400 hover:text-red-600 dark:hover:text-red-400"
                                        title="Delete"
                                    >
                                        <Trash2 size={14} />
                                    </button>
                                </div>
                            </div>
                        </React.Fragment>
                    );
                })}

                {chats.length === 0 && (
                    <div className="text-center py-8 text-gray-500 dark:text-gray-500 text-sm">
                        No chats yet
                    </div>
                )}
            </div>

            {/* Footer */}
            <div className="p-4 w-80">
                <button
                    onClick={() => setSettingsOpen(true)}
                    className="w-full flex items-center gap-3 px-4 py-3 text-gray-600 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white hover:bg-gray-200 dark:hover:bg-gray-900 rounded-lg transition-colors"
                >
                    <Settings size={20} />
                    <span className="text-base font-medium">Settings</span>
                </button>
            </div>
        </div>
    );
};
