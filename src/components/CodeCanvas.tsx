import React, { useState, useEffect } from 'react';
import { X, Download, FileCode2, Copy, Check } from 'lucide-react';
import JSZip from 'jszip';
import { useStore, CodeFile } from '../store/useStore';
import { cn } from '../utils';

// We'll just use a simple textarea for now to make it an interactive editor
// If we want a true code editor, we could pull in react-simple-code-editor or monaco later

interface CodeCanvasProps {
    chatId: string;
    files: CodeFile[];
    onClose: () => void;
}

export const CodeCanvas: React.FC<CodeCanvasProps> = ({ chatId, files, onClose }) => {
    const { updateCodeFile } = useStore();
    const [activeFileName, setActiveFileName] = useState<string | null>(null);
    const [copied, setCopied] = useState(false);
    const [isSaving, setIsSaving] = useState(false);

    // Auto-select the first file if none is selected
    useEffect(() => {
        if (!activeFileName && files.length > 0) {
            setActiveFileName(files[0].name);
        } else if (files.length > 0 && !files.find(f => f.name === activeFileName)) {
            setActiveFileName(files[0].name);
        } else if (files.length === 0) {
            setActiveFileName(null);
        }
    }, [files, activeFileName]);

    const activeFile = files.find(f => f.name === activeFileName);

    const handleContentChange = (e: React.ChangeEvent<HTMLTextAreaElement>) => {
        if (activeFile) {
            updateCodeFile(chatId, activeFile.name, e.target.value, activeFile.language);
        }
    };

    const handleCopy = () => {
        if (activeFile) {
            navigator.clipboard.writeText(activeFile.content);
            setCopied(true);
            setTimeout(() => setCopied(false), 2000);
        }
    };

    const handleExport = async () => {
        try {
            setIsSaving(true);

            if (files.length === 0) return;

            // For a single file, just download it directly
            if (files.length === 1) {
                const file = files[0];
                const blob = new Blob([file.content], { type: 'text/plain;charset=utf-8' });
                const url = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = url;
                a.download = file.name || 'code.txt';
                document.body.appendChild(a);
                a.click();

                // Delay revocation so Safari doesn't cancel the download
                setTimeout(() => {
                    document.body.removeChild(a);
                    URL.revokeObjectURL(url);
                }, 1000);
                alert(`Successfully downloaded ${file.name}`);
                return;
            }

            // For multiple files, create a zip archive
            const zip = new JSZip();
            files.forEach(file => {
                zip.file(file.name, file.content);
            });

            const content = await zip.generateAsync({ type: 'blob' });
            const url = URL.createObjectURL(content);
            const a = document.createElement('a');
            a.href = url;
            a.download = 'consortium-code-export.zip';
            document.body.appendChild(a);
            a.click();

            // Delay revocation so Safari doesn't cancel the download
            setTimeout(() => {
                document.body.removeChild(a);
                URL.revokeObjectURL(url);
            }, 1000);

            alert(`Successfully downloaded ${files.length} files as a zip archive.`);

        } catch (error) {
            console.error("Export error:", error);
            alert("An error occurred while exporting files.");
        } finally {
            setIsSaving(false);
        }
    };

    if (files.length === 0) {
        return (
            <div className="flex-1 flex flex-col pt-16 bg-gray-900 border-l border-gray-800">
                <div className="flex-1 flex flex-col items-center justify-center text-gray-500 p-8 text-center">
                    <FileCode2 size={48} className="mb-4 opacity-20" />
                    <h3 className="text-xl font-medium text-gray-400 mb-2">Code Canvas is Empty</h3>
                    <p className="max-w-md">
                        Enable Code Mode and ask the bots to generate some code. The files they create will appear here.
                    </p>
                </div>
            </div>
        );
    }

    return (
        <div className="flex-1 flex flex-col pt-[52px] bg-gray-950 border-l border-gray-800 h-full overflow-hidden">
            {/* Header / Actions */}
            <div className="h-14 border-b border-gray-800 flex items-center justify-between px-4 bg-gray-900/50 backdrop-blur-sm shrink-0">
                <div className="flex items-center gap-2">
                    <FileCode2 size={18} className="text-emerald-500" />
                    <h2 className="font-semibold text-gray-200">Code Canvas</h2>
                    <span className="bg-gray-800 text-gray-400 text-xs px-2 py-0.5 rounded-full">
                        {files.length} {files.length === 1 ? 'file' : 'files'}
                    </span>
                </div>
                <div className="flex items-center gap-2">
                    <button
                        onClick={handleExport}
                        disabled={isSaving}
                        className="flex items-center gap-1.5 px-3 py-1.5 bg-gray-800 hover:bg-gray-700 text-gray-300 rounded-md text-sm transition-colors disabled:opacity-50"
                    >
                        <Download size={14} />
                        {isSaving ? 'Saving...' : 'Export All'}
                    </button>
                    <button
                        onClick={onClose}
                        className="p-1.5 hover:bg-gray-800 rounded-md text-gray-400 transition-colors"
                        title="Close Canvas"
                    >
                        <X size={18} />
                    </button>
                </div>
            </div>

            <div className="flex flex-1 overflow-hidden">
                {/* File Explorer Sidebar */}
                <div className="w-48 border-r border-gray-800 bg-gray-900/30 overflow-y-auto overflow-x-hidden shrink-0">
                    <div className="p-2 text-xs font-semibold text-gray-500 uppercase tracking-wider">
                        Files
                    </div>
                    <div className="flex flex-col p-2 gap-1 gap-y-1">
                        {files.map((file) => (
                            <button
                                key={file.name}
                                onClick={() => setActiveFileName(file.name)}
                                className={cn(
                                    "flex items-center gap-2 px-2 py-1.5 rounded text-sm text-left truncate transition-colors w-full",
                                    activeFileName === file.name
                                        ? "bg-emerald-500/10 text-emerald-400 font-medium"
                                        : "text-gray-400 hover:bg-gray-800/80 hover:text-gray-300"
                                )}
                                title={file.name}
                            >
                                <span className={cn(
                                    "w-2 h-2 rounded-full shrink-0",
                                    activeFileName === file.name ? "bg-emerald-500" : "bg-gray-700"
                                )} />
                                <span className="truncate">{file.name}</span>
                            </button>
                        ))}
                    </div>
                </div>

                {/* Editor Area */}
                <div className="flex-1 flex flex-col bg-[#1e1e1e] overflow-hidden min-w-0">
                    {/* Editor Header */}
                    {activeFile ? (
                        <>
                            <div className="h-10 bg-[#252526] flex items-center justify-between px-4 border-b border-[#333] shrink-0">
                                <div className="text-sm text-gray-300 font-mono truncate">
                                    {activeFile.name}
                                </div>
                                <div className="flex items-center gap-3">
                                    <span className="text-xs text-gray-500 uppercase">
                                        {activeFile.language}
                                    </span>
                                    <button
                                        onClick={handleCopy}
                                        className="text-gray-400 hover:text-gray-200 transition-colors"
                                        title="Copy Code"
                                    >
                                        {copied ? <Check size={14} className="text-emerald-500" /> : <Copy size={14} />}
                                    </button>
                                </div>
                            </div>

                            {/* Actual Interactive Editor Textarea */}
                            <div className="flex-1 relative">
                                <textarea
                                    value={activeFile.content}
                                    onChange={handleContentChange}
                                    spellCheck={false}
                                    className="absolute inset-0 w-full h-full p-4 bg-transparent text-gray-300 font-mono text-sm leading-relaxed outline-none resize-none"
                                    style={{
                                        tabSize: 4,
                                        // A very basic approximation of a code font structure, waiting for real highlighting later if desired
                                        fontFamily: "'SFMono-Regular', Consolas, 'Liberation Mono', Menlo, Courier, monospace"
                                    }}
                                />
                            </div>
                        </>
                    ) : (
                        <div className="flex-1 flex items-center justify-center text-gray-600">
                            Select a file to view
                        </div>
                    )}
                </div>
            </div>
        </div>
    );
};
