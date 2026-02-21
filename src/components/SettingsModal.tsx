
import React, { useState } from 'react';
import { X, User, Key, Settings as SettingsIcon, Save, Trash2, Book, Image, HelpCircle, Sun, Moon, BookOpen, Eye, EyeOff, ExternalLink, Scale, Shield, FileText, Copy, Check } from 'lucide-react';

import { motion, AnimatePresence } from 'framer-motion';
import { useStore } from '../store/useStore';
import { UserManual } from './UserManual';
import { cn } from '../utils';

type TabType = 'general' | 'api-keys' | 'models' | 'lore' | 'art' | 'manual' | 'legal';

export const SettingsModal: React.FC = () => {
    const {
        apiKeys,
        setApiKey,
        modelIds,
        setModelId,
        userName,
        setUserName,
        userBio,
        setUserBio,
        isSettingsOpen,
        setSettingsOpen,
        loreBook,
        deleteLoreEntry,
        clearLore,
        deleteImage,
        loreBookEnabled,
        toggleLoreBook,
        theme,
        toggleTheme,
    } = useStore();

    const [activeTab, setActiveTab] = useState<TabType>('general');
    const [viewingImage, setViewingImage] = useState<string | null>(null);
    const [visibleKeys, setVisibleKeys] = useState<Record<string, boolean>>({});
    const [copiedKey, setCopiedKey] = useState<string | null>(null);

    const toggleKeyVisibility = (keyName: string) => {
        setVisibleKeys(prev => ({ ...prev, [keyName]: !prev[keyName] }));
    };

    const handleCopy = (keyName: string, value: string) => {
        navigator.clipboard.writeText(value);
        setCopiedKey(keyName);
        setTimeout(() => setCopiedKey(null), 2000);
    };

    if (!isSettingsOpen) return null;

    const tabs = [
        { id: 'general' as TabType, label: 'General', icon: User },
        { id: 'api-keys' as TabType, label: 'API Keys', icon: Key },
        { id: 'models' as TabType, label: 'Models', icon: SettingsIcon },
        { id: 'lore' as TabType, label: 'Lore Book', icon: Book },
        { id: 'art' as TabType, label: 'Art Library', icon: Image },
        { id: 'manual' as TabType, label: 'User Manual', icon: HelpCircle },
        { id: 'legal' as TabType, label: 'Legal', icon: Scale },
    ];

    return (
        <AnimatePresence>
            <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
                <motion.div
                    initial={{ opacity: 0, scale: 0.95 }}
                    animate={{ opacity: 1, scale: 1 }}
                    exit={{ opacity: 0, scale: 0.95 }}
                    className="w-full max-w-6xl h-[80vh] bg-white dark:bg-gray-900 border border-gray-200 dark:border-gray-800 rounded-xl shadow-2xl overflow-hidden flex flex-col"
                >
                    {/* Header */}
                    <div className="relative flex items-center justify-center p-4 border-b border-gray-200 dark:border-gray-800 bg-gray-50 dark:bg-gray-900/80 backdrop-blur-sm">
                        <button
                            onClick={() => setSettingsOpen(false)}
                            className="absolute left-4 p-1.5 text-gray-600 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white hover:bg-gray-200 dark:hover:bg-gray-800 rounded-lg transition-colors z-10 no-drag"
                        >
                            <X size={20} />
                        </button>
                        <h2 className="text-xl font-bold text-gray-900 dark:text-white">Settings</h2>
                    </div>

                    {/* Content */}
                    <div className="flex flex-1 overflow-hidden">
                        {/* Sidebar */}
                        <div className="w-56 bg-gray-50 dark:bg-gray-900 border-r border-gray-200 dark:border-gray-800 p-3 space-y-1">
                            {tabs.map((tab) => {
                                const Icon = tab.icon;
                                return (
                                    <button
                                        key={tab.id}
                                        onClick={() => setActiveTab(tab.id)}
                                        className={cn(
                                            "w-full flex items-center gap-3 px-4 py-3 rounded-lg font-medium transition-all",
                                            activeTab === tab.id
                                                ? "bg-blue-600 text-white shadow-lg"
                                                : "text-gray-600 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white hover:bg-gray-200 dark:hover:bg-gray-800"
                                        )}
                                    >
                                        <Icon size={18} />
                                        {tab.label}
                                    </button>
                                );
                            })}
                        </div>

                        {/* Main Content */}
                        <div className="flex-1 overflow-y-auto p-6">
                            {activeTab === 'general' && (
                                <div className="space-y-6">
                                    <div>
                                        <h3 className="text-lg font-semibold text-gray-900 dark:text-white mb-4">General Settings</h3>
                                        <div className="space-y-4">
                                            {/* Theme Toggle */}
                                            <div className="flex items-center justify-between p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700">
                                                <div className="flex items-center gap-3">
                                                    <div className={cn("p-2 rounded-lg", theme === 'dark' ? 'bg-purple-500/20 text-purple-400' : 'bg-orange-500/20 text-orange-400')}>
                                                        {theme === 'dark' ? <Moon size={20} /> : <Sun size={20} />}
                                                    </div>
                                                    <div>
                                                        <h4 className="text-sm font-medium text-gray-900 dark:text-white">Appearance</h4>
                                                        <p className="text-xs text-gray-600 dark:text-gray-400">Toggle between light and dark mode</p>
                                                    </div>
                                                </div>
                                                <button
                                                    onClick={toggleTheme}
                                                    className={cn(
                                                        "relative inline-flex h-6 w-11 items-center rounded-full transition-colors focus:outline-none focus:ring-2 focus:ring-blue-500 focus:ring-offset-2 focus:ring-offset-white dark:focus:ring-offset-gray-900",
                                                        theme === 'dark' ? 'bg-blue-600' : 'bg-gray-600'
                                                    )}
                                                >
                                                    <span
                                                        className={cn(
                                                            "inline-block h-4 w-4 transform rounded-full bg-white transition-transform",
                                                            theme === 'dark' ? 'translate-x-6' : 'translate-x-1'
                                                        )}
                                                    />
                                                </button>
                                            </div>

                                            <div className="space-y-2">
                                                <label className="text-sm font-medium text-gray-700 dark:text-gray-400">
                                                    Display Name
                                                </label>
                                                <input
                                                    type="text"
                                                    value={userName}
                                                    onChange={(e) => setUserName(e.target.value)}
                                                    className="w-full px-4 py-3 bg-white dark:bg-gray-800 border border-gray-300 dark:border-gray-700 rounded-lg text-gray-900 dark:text-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                    placeholder="Enter your name"
                                                />
                                                <p className="text-xs text-gray-500 dark:text-gray-500">This is how you'll appear in the chat</p>
                                            </div>

                                            <div className="space-y-2">
                                                <label className="text-sm font-medium text-gray-700 dark:text-gray-400">
                                                    About Me (Bio)
                                                </label>
                                                <textarea
                                                    ref={(el) => {
                                                        if (el) {
                                                            el.style.height = 'auto';
                                                            el.style.height = el.scrollHeight + 'px';
                                                        }
                                                    }}
                                                    value={userBio}
                                                    onChange={(e) => {
                                                        setUserBio(e.target.value);
                                                        e.target.style.height = 'auto';
                                                        e.target.style.height = e.target.scrollHeight + 'px';
                                                    }}
                                                    className="w-full px-4 py-3 bg-white dark:bg-gray-800 border border-gray-300 dark:border-gray-700 rounded-lg text-gray-900 dark:text-white focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent min-h-[100px] resize-none overflow-hidden"
                                                    placeholder="Tell the bots about yourself..."
                                                />
                                                <p className="text-xs text-gray-500 dark:text-gray-500">This information will be visible to all bots to help them know you better.</p>
                                            </div>
                                        </div>


                                    </div>
                                </div>
                            )}

                            {activeTab === 'api-keys' && (
                                <div className="space-y-6">
                                    <div>
                                        <h3 className="text-lg font-semibold text-gray-900 dark:text-white mb-1">API Keys</h3>
                                        <p className="text-sm text-gray-600 dark:text-gray-400 mb-6">Securely store your API keys to enable AI models</p>
                                    </div>

                                    <div className="space-y-8">
                                        {/* Language Models Section */}
                                        <div className="space-y-4">
                                            <h4 className="text-sm font-semibold text-gray-500 dark:text-gray-400 uppercase tracking-wider">Language Models</h4>

                                            {/* Gemini */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        Gemini API Key
                                                    </label>
                                                    <a href="https://aistudio.google.com/app/apikey" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.gemini ? "text" : "password"}
                                                        value={apiKeys.gemini}
                                                        onChange={(e) => setApiKey('gemini', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter Gemini API Key"
                                                    />
                                                    {apiKeys.gemini && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('gemini')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.gemini ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.gemini ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('gemini', apiKeys.gemini)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'gemini' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'gemini' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'gemini' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>

                                            {/* OpenAI */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        ChatGPT API Key
                                                    </label>
                                                    <a href="https://platform.openai.com/api-keys" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.openai ? "text" : "password"}
                                                        value={apiKeys.openai}
                                                        onChange={(e) => setApiKey('openai', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter OpenAI API Key"
                                                    />
                                                    {apiKeys.openai && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('openai')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.openai ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.openai ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('openai', apiKeys.openai)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'openai' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'openai' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'openai' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>

                                            {/* Anthropic */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        Claude API Key
                                                    </label>
                                                    <a href="https://console.anthropic.com/settings/keys" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.anthropic ? "text" : "password"}
                                                        value={apiKeys.anthropic}
                                                        onChange={(e) => setApiKey('anthropic', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter Anthropic API Key"
                                                    />
                                                    {apiKeys.anthropic && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('anthropic')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.anthropic ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.anthropic ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('anthropic', apiKeys.anthropic)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'anthropic' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'anthropic' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'anthropic' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>

                                            {/* xAI (Grok) */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        Grok API Key
                                                    </label>
                                                    <a href="https://console.x.ai/" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.grok ? "text" : "password"}
                                                        value={apiKeys.grok}
                                                        onChange={(e) => setApiKey('grok', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter xAI API Key"
                                                    />
                                                    {apiKeys.grok && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('grok')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.grok ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.grok ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('grok', apiKeys.grok)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'grok' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'grok' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'grok' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>

                                            {/* Together AI */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        Llama API Key (via Together AI)
                                                    </label>
                                                    <a href="https://api.together.xyz/settings/api-keys" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.together ? "text" : "password"}
                                                        value={apiKeys.together}
                                                        onChange={(e) => setApiKey('together', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter Together AI API Key"
                                                    />
                                                    {apiKeys.together && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('together')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.together ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.together ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('together', apiKeys.together)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'together' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'together' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'together' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>

                                            {/* DeepSeek */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        DeepSeek API Key
                                                    </label>
                                                    <a href="https://api.together.xyz/settings/api-keys" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.deepseek ? "text" : "password"}
                                                        value={apiKeys.deepseek}
                                                        onChange={(e) => setApiKey('deepseek', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter DeepSeek API Key"
                                                    />
                                                    {apiKeys.deepseek && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('deepseek')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.deepseek ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.deepseek ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('deepseek', apiKeys.deepseek)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'deepseek' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'deepseek' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'deepseek' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>
                                        </div>

                                        {/* Tools & Services Section */}
                                        <div className="space-y-4">
                                            <h4 className="text-sm font-semibold text-gray-500 dark:text-gray-400 uppercase tracking-wider pt-4 border-t border-gray-200 dark:border-gray-700">Tools & Services</h4>

                                            {/* Tavily */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        Tavily API Key (Web Search)
                                                    </label>
                                                    <a href="https://app.tavily.com/home" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.tavily ? "text" : "password"}
                                                        value={apiKeys.tavily}
                                                        onChange={(e) => setApiKey('tavily', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter Tavily API Key"
                                                    />
                                                    {apiKeys.tavily && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('tavily')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.tavily ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.tavily ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('tavily', apiKeys.tavily)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'tavily' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'tavily' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'tavily' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>

                                            {/* Stability AI */}
                                            <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                                <div className="flex items-center justify-between">
                                                    <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                        Stability AI API Key (Image Generation)
                                                    </label>
                                                    <a href="https://platform.stability.ai/" target="_blank" rel="noopener noreferrer" className="text-xs text-blue-600 dark:text-blue-400 hover:underline flex items-center gap-1">
                                                        Get API Key <ExternalLink size={12} />
                                                    </a>
                                                </div>
                                                <div className="flex gap-2 relative">
                                                    <input
                                                        type={visibleKeys.stability ? "text" : "password"}
                                                        value={apiKeys.stability}
                                                        onChange={(e) => setApiKey('stability', e.target.value.trim())}
                                                        className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-white border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 pr-20 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent"
                                                        placeholder="Enter Stability API Key"
                                                    />
                                                    {apiKeys.stability && (
                                                        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
                                                            <button
                                                                onClick={() => toggleKeyVisibility('stability')}
                                                                className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 transition-colors"
                                                                title={visibleKeys.stability ? "Hide API Key" : "Show API Key"}
                                                            >
                                                                {visibleKeys.stability ? <EyeOff size={16} /> : <Eye size={16} />}
                                                            </button>
                                                            <button
                                                                onClick={() => handleCopy('stability', apiKeys.stability)}
                                                                className={cn("p-1.5 transition-colors", copiedKey === 'stability' ? "text-green-500" : "text-gray-400 hover:text-gray-600 dark:hover:text-gray-300")}
                                                                title={copiedKey === 'stability' ? "Copied!" : "Copy to clipboard"}
                                                            >
                                                                {copiedKey === 'stability' ? <Check size={16} /> : <Copy size={16} />}
                                                            </button>
                                                        </div>
                                                    )}
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            )}

                            {activeTab === 'models' && (
                                <div className="space-y-6">
                                    <div>
                                        <h3 className="text-lg font-semibold text-gray-900 dark:text-white mb-1">Model Configuration</h3>
                                        <p className="text-sm text-gray-600 dark:text-gray-400 mb-6">Customize which model to use for each AI provider</p>
                                    </div>

                                    <div className="space-y-5">
                                        {/* Gemini */}
                                        <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                            <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                Gemini Model ID
                                            </label>
                                            <input
                                                type="text"
                                                value={modelIds.gemini}
                                                onChange={(e) => setModelId('gemini', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-300 text-sm border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent font-mono"
                                                placeholder="e.g., gemini-1.5-flash"
                                            />
                                        </div>

                                        {/* OpenAI */}
                                        <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                            <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                OpenAI Model ID
                                            </label>
                                            <input
                                                type="text"
                                                value={modelIds.openai}
                                                onChange={(e) => setModelId('openai', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-300 text-sm border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent font-mono"
                                                placeholder="e.g., gpt-4o-mini"
                                            />
                                        </div>

                                        {/* Anthropic */}
                                        <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                            <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                Anthropic Model ID
                                            </label>
                                            <input
                                                type="text"
                                                value={modelIds.anthropic}
                                                onChange={(e) => setModelId('anthropic', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-300 text-sm border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent font-mono"
                                                placeholder="e.g., claude-3-haiku-20240307"
                                            />
                                        </div>

                                        {/* xAI (Grok) */}
                                        <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                            <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                xAI (Grok) Model ID
                                            </label>
                                            <input
                                                type="text"
                                                value={modelIds.grok}
                                                onChange={(e) => setModelId('grok', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-300 text-sm border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent font-mono"
                                                placeholder="e.g., grok-beta"
                                            />
                                        </div>

                                        {/* Together AI */}
                                        <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                            <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                Together AI (Llama) Model ID
                                            </label>
                                            <input
                                                type="text"
                                                value={modelIds.together}
                                                onChange={(e) => setModelId('together', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-300 text-sm border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent font-mono"
                                                placeholder="e.g., meta-llama/Meta-Llama-3.1-8B-Instruct-Turbo"
                                            />
                                        </div>

                                        {/* DeepSeek */}
                                        <div className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 space-y-2">
                                            <label className="block text-sm font-medium text-gray-900 dark:text-white">
                                                DeepSeek Model ID
                                            </label>
                                            <input
                                                type="text"
                                                value={modelIds.deepseek}
                                                onChange={(e) => setModelId('deepseek', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-300 text-sm border border-gray-300 dark:border-gray-600 rounded-lg px-4 py-2.5 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:border-transparent font-mono"
                                                placeholder="e.g., deepseek-ai/deepseek-llm-67b-chat"
                                            />
                                        </div>
                                    </div>
                                </div>
                            )}

                            {activeTab === 'lore' && (
                                <div className="space-y-6">
                                    <div className="flex items-center justify-between mb-4">
                                        <div className="flex items-center gap-4">
                                            <h3 className="text-lg font-medium text-gray-900 dark:text-white flex items-center gap-2">
                                                <BookOpen size={20} className="text-indigo-400" />
                                                Lore Book Entries ({loreBook.length})
                                            </h3>
                                            <button
                                                onClick={toggleLoreBook}
                                                className={cn(
                                                    "px-3 py-1 rounded-full text-xs font-medium transition-colors border",
                                                    loreBookEnabled
                                                        ? 'bg-indigo-500/20 text-indigo-300 border-indigo-500/50 hover:bg-indigo-500/30'
                                                        : 'bg-gray-700/50 text-gray-400 border-gray-600 hover:bg-gray-700'
                                                )}
                                            >
                                                {loreBookEnabled ? 'Enabled' : 'Disabled'}
                                            </button>
                                        </div>
                                        <button
                                            onClick={() => {
                                                if (confirm('Are you sure you want to clear all lore? This cannot be undone.')) {
                                                    clearLore();
                                                }
                                            }}
                                            className="text-xs text-red-400 hover:text-red-300 hover:underline"
                                        >
                                            Clear All Lore
                                        </button>
                                    </div>

                                    {loreBook.length === 0 ? (
                                        <div className="text-center py-12">
                                            <Book className="mx-auto mb-4 text-gray-600" size={48} />
                                            <h4 className="text-lg font-medium text-gray-400 mb-2">No lore entries yet</h4>
                                            <p className="text-sm text-gray-500">
                                                Bots can add memorable moments by ending their responses with<br />
                                                <code className="px-2 py-1 bg-gray-200 dark:bg-gray-800 rounded text-blue-600 dark:text-blue-400 font-mono text-xs">[LORE: your note here]</code>
                                            </p>
                                        </div>
                                    ) : (
                                        <>
                                            <div className="space-y-3">
                                                {loreBook.slice().reverse().map((entry) => (
                                                    <div key={entry.id} className="p-4 bg-gray-100 dark:bg-gray-800/50 rounded-lg border border-gray-200 dark:border-gray-700 hover:border-gray-600 transition-colors">
                                                        <div className="flex items-start justify-between gap-3">
                                                            <div className="flex-1 min-w-0">
                                                                <div className="flex items-center gap-2 mb-2">
                                                                    <span className="text-xs font-semibold text-blue-400">✨ {entry.author}</span>
                                                                    <span className="text-xs text-gray-500">
                                                                        {new Date(entry.timestamp).toLocaleDateString()} at {new Date(entry.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}
                                                                    </span>
                                                                </div>
                                                                <p className="text-sm text-gray-300 leading-relaxed">"{entry.content}"</p>
                                                            </div>
                                                            <button
                                                                onClick={() => deleteLoreEntry(entry.id)}
                                                                className="flex-shrink-0 p-2 text-gray-500 hover:text-red-400 hover:bg-red-500/10 rounded-lg transition-colors"
                                                                title="Delete entry"
                                                            >
                                                                <Trash2 size={16} />
                                                            </button>
                                                        </div>
                                                    </div>
                                                ))}
                                            </div>
                                        </>
                                    )}
                                </div>
                            )}

                            {activeTab === 'art' && (
                                <div className="space-y-6">
                                    <div>
                                        <h3 className="text-lg font-semibold text-gray-900 dark:text-white mb-1">🎨 Art Library</h3>
                                        <p className="text-sm text-gray-600 dark:text-gray-400 mb-6">Gallery of all images generated by the bots</p>
                                    </div>

                                    {(() => {
                                        // Collect all images from all chats
                                        const allImages = useStore.getState().chats.flatMap(chat =>
                                            chat.messages
                                                .filter(m => m.imageUrl)
                                                .map(m => ({
                                                    ...m,
                                                    chatTitle: chat.title
                                                }))
                                        ).sort((a, b) => b.timestamp - a.timestamp);

                                        if (allImages.length === 0) {
                                            return (
                                                <div className="text-center py-12">
                                                    <Image className="mx-auto mb-4 text-gray-600" size={48} />
                                                    <h4 className="text-lg font-medium text-gray-400 mb-2">No art generated yet</h4>
                                                    <p className="text-sm text-gray-500">
                                                        Ask the bots to generate images using<br />
                                                        <code className="px-2 py-1 bg-gray-200 dark:bg-gray-800 rounded text-blue-600 dark:text-blue-400 font-mono text-xs">[IMAGE: prompt]</code>
                                                    </p>
                                                </div>
                                            );
                                        }

                                        return (
                                            <div className="grid grid-cols-2 md:grid-cols-3 gap-4">
                                                {allImages.map((img) => (
                                                    <div key={img.id} className="group relative aspect-square bg-gray-800 rounded-lg overflow-hidden border border-gray-700">
                                                        <img
                                                            src={img.imageUrl}
                                                            alt="Generated Art"
                                                            className="w-full h-full object-cover transition-transform duration-300 group-hover:scale-110 cursor-pointer"
                                                            onClick={() => setViewingImage(img.imageUrl!)}
                                                        />
                                                        <div className="absolute inset-0 bg-black/60 opacity-0 group-hover:opacity-100 transition-opacity flex flex-col justify-between p-3 pointer-events-none">
                                                            <div className="text-xs text-gray-300 line-clamp-2">
                                                                {img.chatTitle}
                                                            </div>
                                                            <div className="flex justify-end gap-2 pointer-events-auto">
                                                                <button
                                                                    onClick={() => setViewingImage(img.imageUrl!)}
                                                                    className="p-2 bg-blue-500/80 text-white rounded-lg hover:bg-blue-600 transition-colors"
                                                                    title="View Fullscreen"
                                                                >
                                                                    <Eye size={16} />
                                                                </button>
                                                                <button
                                                                    onClick={(e) => {
                                                                        e.stopPropagation();
                                                                        if (confirm('Delete this image? This will remove it from the chat history.')) {
                                                                            deleteImage(img.imageUrl!);
                                                                        }
                                                                    }}
                                                                    className="p-2 bg-red-500/80 text-white rounded-lg hover:bg-red-600 transition-colors"
                                                                    title="Delete Image"
                                                                >
                                                                    <Trash2 size={16} />
                                                                </button>
                                                            </div>
                                                        </div>
                                                        <div className="absolute bottom-0 left-0 right-0 bg-gradient-to-t from-black/80 to-transparent p-2 opacity-100 group-hover:opacity-0 transition-opacity pointer-events-none">
                                                            <div className="text-xs text-white font-medium truncate">
                                                                {new Date(img.timestamp).toLocaleDateString()}
                                                            </div>
                                                        </div>
                                                    </div>
                                                ))}
                                            </div>
                                        );
                                    })()}
                                </div>
                            )}

                            {activeTab === 'manual' && (
                                <UserManual />
                            )}

                            {activeTab === 'legal' && (
                                <div className="space-y-8 max-w-3xl mx-auto">
                                    <div>
                                        <h3 className="text-2xl font-bold text-gray-900 dark:text-white mb-2">Legal Information</h3>
                                        <p className="text-gray-600 dark:text-gray-400">
                                            Terms of Use, Privacy Policy, and Disclaimers for Consortium.
                                        </p>
                                    </div>

                                    {/* Privacy Policy */}
                                    <section className="space-y-4">
                                        <h4 className="text-xl font-semibold text-gray-900 dark:text-white flex items-center gap-2">
                                            <Shield size={20} className="text-blue-500" />
                                            Privacy Policy
                                        </h4>
                                        <div className="prose dark:prose-invert text-sm text-gray-600 dark:text-gray-300 space-y-3 bg-gray-50 dark:bg-gray-800/50 p-6 rounded-xl border border-gray-200 dark:border-gray-700">
                                            <p><strong>Last Updated: {new Date().toLocaleDateString()}</strong></p>

                                            <p>
                                                <strong>Baz Studios LLC</strong> ("we," "our," or "us") respects your privacy. This Privacy Policy explains how we handle your data in the Consortium application.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">1. Data Storage & Local First Architecture</h5>
                                            <p>
                                                Consortium is designed as a <strong>local-first application</strong>. All of your chat history, settings, custom personas, and API keys are stored locally on your device using your browser's LocalStorage or file system. <strong>We do not have access to your personal data, chat logs, or API keys.</strong> We do not operate a central server that syncs or stores your private conversations.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">2. Third-Party AI Providers</h5>
                                            <p>
                                                To function, Consortium sends your text prompts and images to third-party Artificial Intelligence providers based on the API keys you provide. These providers include, but are not limited to:
                                            </p>
                                            <ul className="list-disc pl-5 space-y-1">
                                                <li>OpenAI (ChatGPT)</li>
                                                <li>Anthropic (Claude)</li>
                                                <li>Google (Gemini)</li>
                                                <li>xAI (Grok)</li>
                                                <li>Together AI (Llama)</li>
                                                <li>DeepSeek</li>
                                                <li>Stability AI (Image Generation)</li>
                                                <li>Tavily (Web Search)</li>
                                            </ul>
                                            <p>
                                                When you send a message, the content of that specific conversation is transmitted securely (via HTTPS) directly from your device to the respective provider's API. <strong>We do not act as a middleman for these requests.</strong> You are subject to the Privacy Policies and Terms of Service of these third-party providers when you use their models.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">3. Data Usage</h5>
                                            <p>
                                                We do not collect, sell, or share your personal data. We do not use analytics trackers or advertising SDKs within the application.
                                            </p>
                                        </div>
                                    </section>

                                    {/* Terms of Use (EULA) */}
                                    <section className="space-y-4">
                                        <h4 className="text-xl font-semibold text-gray-900 dark:text-white flex items-center gap-2">
                                            <FileText size={20} className="text-purple-500" />
                                            Terms of Use (EULA)
                                        </h4>
                                        <div className="prose dark:prose-invert text-sm text-gray-600 dark:text-gray-300 space-y-3 bg-gray-50 dark:bg-gray-800/50 p-6 rounded-xl border border-gray-200 dark:border-gray-700">
                                            <p>
                                                By downloading or using the app, these terms will automatically apply to you – you should make sure therefore that you read them carefully before using the app.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">1. User Responsibility for API Costs</h5>
                                            <p>
                                                Consortium is a "Bring Your Own Key" (BYOK) application. You are solely responsible for obtaining valid API keys from third-party providers (e.g., OpenAI, Anthropic) and for paying any fees associated with your usage of those APIs. <strong>Baz Studios LLC is not responsible for any charges incurred on your third-party accounts.</strong>
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">2. Content Disclaimer</h5>
                                            <p>
                                                The content generated by the AI models is automated and may be inaccurate, offensive, or inappropriate. Baz Studios LLC does not control and is not responsible for the generated content. You use the AI outputs at your own risk. **Users are responsible for the content they generate and must not use the application to create harmful or illegal content.**
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">3. Zero Tolerance Policy</h5>
                                            <p>
                                                We have a **Zero Tolerance Policy** for objectionable content. Since Consortium is a local-first application, we do not monitor your chats. However, generating illegal, abusive, or harmful content violates the Terms of Service of the AI providers (e.g., OpenAI, Anthropic) and may result in the **revocation of your API keys** by those providers. Additionally, using this application to generate such content is a violation of this EULA and terminates your license to use the software.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">4. Content Filtering & Reporting</h5>
                                            <p>
                                                While we do not monitor private local chats, we provide mechanisms to filter and report content. If you encounter inappropriate content generated by the AI, you can report it to support@bazstudios.com. We investigate all reports within 24 hours and take appropriate action, including blocking offending users or adjusting content filters.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">5. Age Restriction</h5>
                                            <p>
                                                You must be at least **17 years old** to use this application. By using Consortium, you confirm that you meet this age requirement.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">6. Prohibited Uses</h5>
                                            <p>
                                                You agree not to use the application to generate content that is illegal, harmful, threatening, abusive, harassing, defamatory, or otherwise objectionable. You must comply with the Usage Policies of the respective AI providers.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">7. No Warranty</h5>
                                            <p>
                                                The application is provided "as is," with all faults, defects, bugs, and errors. Baz Studios LLC expressly disclaims all warranties, express or implied, including without limitation implied warranties of merchantability, fitness for a particular purpose, and non-infringement.
                                            </p>

                                            <h5 className="font-bold text-gray-900 dark:text-white mt-4">8. Limitation of Liability</h5>
                                            <p>
                                                In no event shall Baz Studios LLC be liable for any direct, indirect, incidental, special, exemplary, or consequential damages (including, but not limited to, procurement of substitute goods or services; loss of use, data, or profits; or business interruption) however caused.
                                            </p>
                                        </div>
                                    </section>

                                    {/* Contact */}
                                    <section className="pt-4 border-t border-gray-200 dark:border-gray-800">
                                        <p className="text-sm text-gray-500 text-center">
                                            &copy; {new Date().getFullYear()} Baz Studios LLC. All rights reserved.<br />
                                            For support or inquiries, please contact us at support@bazstudios.com
                                        </p>
                                    </section>
                                </div>
                            )}
                        </div>
                    </div>

                    {/* Footer */}
                    <div className="p-4 border-t border-gray-200 dark:border-gray-800 bg-gray-50 dark:bg-gray-900/80 backdrop-blur-sm flex justify-between items-center">
                        <button
                            onClick={() => {
                                if (confirm('WARNING: This will delete ALL chats, settings, and API keys. This action cannot be undone. Are you sure you want to reset the app to defaults?')) {
                                    localStorage.clear();
                                    window.location.reload();
                                }
                            }}
                            className="flex items-center gap-2 px-6 py-2.5 bg-red-500/10 hover:bg-red-500/20 text-red-500 hover:text-red-600 border border-red-500/20 rounded-lg transition-colors font-medium shadow-sm hover:shadow-md"
                        >
                            <Trash2 size={18} />
                            Reset App to Defaults
                        </button>

                        <button
                            onClick={() => setSettingsOpen(false)}
                            className="flex items-center gap-2 px-6 py-2.5 bg-blue-600 hover:bg-blue-700 text-white rounded-lg font-medium transition-colors shadow-md hover:shadow-lg"
                        >
                            <Save size={18} />
                            Save Changes
                        </button>
                    </div>

                    {/* Lightbox Overlay */}
                    <AnimatePresence>
                        {viewingImage && (
                            <motion.div
                                initial={{ opacity: 0 }}
                                animate={{ opacity: 1 }}
                                exit={{ opacity: 0 }}
                                onClick={() => setViewingImage(null)}
                                className="absolute inset-0 z-[60] bg-black/95 flex items-center justify-center p-4 cursor-zoom-out"
                            >
                                <motion.img
                                    initial={{ scale: 0.9, opacity: 0 }}
                                    animate={{ scale: 1, opacity: 1 }}
                                    exit={{ scale: 0.9, opacity: 0 }}
                                    src={viewingImage}
                                    alt="Full size"
                                    className="max-w-full max-h-full object-contain rounded-lg shadow-2xl"
                                    onClick={(e) => e.stopPropagation()}
                                />
                                <button
                                    onClick={() => setViewingImage(null)}
                                    className="absolute top-4 right-4 p-2 bg-white/10 hover:bg-white/20 text-white rounded-full transition-colors"
                                >
                                    <X size={24} />
                                </button>
                            </motion.div>
                        )}
                    </AnimatePresence>
                </motion.div>
            </div>
        </AnimatePresence>
    );
};
