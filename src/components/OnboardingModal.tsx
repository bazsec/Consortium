import React, { useState } from 'react';
import { useStore } from '../store/useStore';
import { Key, Check, ArrowRight, Shield, ExternalLink } from 'lucide-react';
import { motion, AnimatePresence } from 'framer-motion';

export const OnboardingModal: React.FC = () => {
    const {
        hasCompletedOnboarding,
        completeOnboarding,
        apiKeys,
        setApiKey,
        userName,
        setUserName
    } = useStore();

    const [step, setStep] = useState(1);

    if (hasCompletedOnboarding) return null;

    const hasAtLeastOneKey = Object.values(apiKeys).some(key => key.length > 0);

    return (
        <div className="fixed inset-0 z-[100] flex items-center justify-center bg-gray-50 dark:bg-gray-950">


            <motion.div
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                className="w-full max-w-2xl bg-white dark:bg-gray-900 border border-gray-200 dark:border-gray-800 rounded-2xl shadow-2xl overflow-hidden relative z-10"
            >
                {/* Progress Bar */}
                <div className="h-1 bg-gray-100 dark:bg-gray-800 w-full">
                    <motion.div
                        className="h-full bg-blue-600"
                        initial={{ width: '0%' }}
                        animate={{ width: step === 1 ? '50%' : '100%' }}
                    />
                </div>

                <div className="p-8">
                    <AnimatePresence mode="wait">
                        {step === 1 ? (
                            <motion.div
                                key="step1"
                                initial={{ opacity: 0, x: 20 }}
                                animate={{ opacity: 1, x: 0 }}
                                exit={{ opacity: 0, x: -20 }}
                                className="space-y-6"
                            >
                                <div className="text-center space-y-4">
                                    <div className="w-20 h-20 mx-auto bg-blue-600/20 rounded-2xl flex items-center justify-center shadow-lg shadow-blue-900/20">
                                        <img src="./consortium.svg" alt="Consortium" className="w-12 h-12" />
                                    </div>
                                    <h1 className="text-3xl font-bold text-gray-900 dark:text-white">Welcome to Consortium</h1>
                                    <p className="text-gray-600 dark:text-gray-400 max-w-md mx-auto">
                                        Your private, multi-AI command center. Chat with Gemini, GPT-4, Claude, and Grok all in one place.
                                    </p>
                                </div>

                                <div className="bg-blue-50 dark:bg-blue-900/20 border border-blue-200 dark:border-blue-500/30 rounded-xl p-4 flex gap-4 items-start">
                                    <Shield className="text-blue-600 dark:text-blue-400 flex-shrink-0 mt-1" size={24} />
                                    <div>
                                        <h3 className="font-medium text-blue-800 dark:text-blue-300">Privacy First</h3>
                                        <p className="text-sm text-blue-700/70 dark:text-blue-200/70 mt-1">
                                            Consortium is a "Bring Your Own Key" app. Your API keys are stored locally on your device and never sent to our servers.
                                        </p>
                                    </div>
                                </div>

                                <div className="space-y-2">
                                    <label className="block text-sm font-medium text-gray-700 dark:text-gray-300">What should we call you?</label>
                                    <input
                                        type="text"
                                        value={userName}
                                        onChange={(e) => setUserName(e.target.value)}
                                        className="w-full bg-gray-100 dark:bg-gray-800 border border-gray-200 dark:border-gray-700 rounded-lg px-4 py-3 text-gray-900 dark:text-white focus:ring-2 focus:ring-blue-500 focus:outline-none placeholder:text-gray-400 dark:placeholder:text-gray-500"
                                        placeholder="Enter your name"
                                    />
                                </div>

                                <div className="flex justify-end pt-4">
                                    <button
                                        onClick={() => setStep(2)}
                                        className="flex items-center gap-2 px-6 py-3 bg-blue-600 hover:bg-blue-700 text-white rounded-lg font-medium transition-colors shadow-md hover:shadow-lg"
                                    >
                                        Next Step
                                        <ArrowRight size={18} />
                                    </button>
                                </div>
                            </motion.div>
                        ) : (
                            <motion.div
                                key="step2"
                                initial={{ opacity: 0, x: 20 }}
                                animate={{ opacity: 1, x: 0 }}
                                exit={{ opacity: 0, x: -20 }}
                                className="space-y-6"
                            >
                                <div className="text-center mb-8">
                                    <h2 className="text-2xl font-bold text-gray-900 dark:text-white">Connect Your Intelligence</h2>
                                    <p className="text-gray-600 dark:text-gray-400">Add at least one API key to get started.</p>
                                </div>

                                <div className="space-y-4 max-h-[400px] overflow-y-auto pr-2 scrollbar-thin scrollbar-thumb-gray-200 dark:scrollbar-thumb-gray-700">
                                    {/* Gemini */}
                                    <div className="p-4 bg-gray-50 dark:bg-gray-800/50 rounded-xl border border-gray-200 dark:border-gray-700 space-y-3">
                                        <div className="flex items-center justify-between">
                                            <div className="flex items-center gap-2">
                                                <span className="font-medium text-gray-900 dark:text-white">Google Gemini</span>
                                                <span className="px-2 py-0.5 bg-green-500/10 dark:bg-green-500/20 text-green-600 dark:text-green-400 text-xs rounded-full border border-green-500/20 dark:border-green-500/30">Free Tier Available</span>
                                            </div>
                                            <a
                                                href="https://aistudio.google.com/app/apikey"
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                className="text-xs text-blue-600 dark:text-blue-400 hover:text-blue-500 dark:hover:text-blue-300 flex items-center gap-1"
                                            >
                                                Get Key <ExternalLink size={10} />
                                            </a>
                                        </div>
                                        <div className="relative">
                                            <Key className="absolute left-3 top-1/2 -translate-y-1/2 text-gray-400 dark:text-gray-500" size={16} />
                                            <input
                                                type="password"
                                                value={apiKeys.gemini}
                                                onChange={(e) => setApiKey('gemini', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 border border-gray-200 dark:border-gray-600 rounded-lg pl-10 pr-4 py-2.5 text-gray-900 dark:text-white focus:ring-2 focus:ring-blue-500 focus:outline-none text-sm placeholder:text-gray-400 dark:placeholder:text-gray-500"
                                                placeholder="AIzaSy..."
                                            />
                                        </div>
                                    </div>

                                    {/* ChatGPT */}
                                    <div className="p-4 bg-gray-50 dark:bg-gray-800/50 rounded-xl border border-gray-200 dark:border-gray-700 space-y-3">
                                        <div className="flex items-center justify-between">
                                            <span className="font-medium text-gray-900 dark:text-white">ChatGPT</span>
                                            <a
                                                href="https://platform.openai.com/api-keys"
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                className="text-xs text-blue-600 dark:text-blue-400 hover:text-blue-500 dark:hover:text-blue-300 flex items-center gap-1"
                                            >
                                                Get Key <ExternalLink size={10} />
                                            </a>
                                        </div>
                                        <div className="relative">
                                            <Key className="absolute left-3 top-1/2 -translate-y-1/2 text-gray-400 dark:text-gray-500" size={16} />
                                            <input
                                                type="password"
                                                value={apiKeys.openai}
                                                onChange={(e) => setApiKey('openai', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 border border-gray-200 dark:border-gray-600 rounded-lg pl-10 pr-4 py-2.5 text-gray-900 dark:text-white focus:ring-2 focus:ring-blue-500 focus:outline-none text-sm placeholder:text-gray-400 dark:placeholder:text-gray-500"
                                                placeholder="sk-..."
                                            />
                                        </div>
                                    </div>

                                    {/* Anthropic */}
                                    <div className="p-4 bg-gray-50 dark:bg-gray-800/50 rounded-xl border border-gray-200 dark:border-gray-700 space-y-3">
                                        <div className="flex items-center justify-between">
                                            <span className="font-medium text-gray-900 dark:text-white">Anthropic (Claude)</span>
                                            <a
                                                href="https://console.anthropic.com/settings/keys"
                                                target="_blank"
                                                rel="noopener noreferrer"
                                                className="text-xs text-blue-600 dark:text-blue-400 hover:text-blue-500 dark:hover:text-blue-300 flex items-center gap-1"
                                            >
                                                Get Key <ExternalLink size={10} />
                                            </a>
                                        </div>
                                        <div className="relative">
                                            <Key className="absolute left-3 top-1/2 -translate-y-1/2 text-gray-400 dark:text-gray-500" size={16} />
                                            <input
                                                type="password"
                                                value={apiKeys.anthropic}
                                                onChange={(e) => setApiKey('anthropic', e.target.value)}
                                                className="w-full bg-white dark:bg-gray-900 border border-gray-200 dark:border-gray-600 rounded-lg pl-10 pr-4 py-2.5 text-gray-900 dark:text-white focus:ring-2 focus:ring-blue-500 focus:outline-none text-sm placeholder:text-gray-400 dark:placeholder:text-gray-500"
                                                placeholder="sk-ant-..."
                                            />
                                        </div>
                                    </div>
                                </div>

                                <div className="flex justify-between items-center pt-4 border-t border-gray-200 dark:border-gray-800">
                                    <button
                                        onClick={() => setStep(1)}
                                        className="text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-white text-sm font-medium"
                                    >
                                        Back
                                    </button>
                                    <button
                                        onClick={completeOnboarding}
                                        disabled={!hasAtLeastOneKey}
                                        className={`flex items-center gap-2 px-6 py-3 rounded-lg font-medium transition-colors shadow-md ${hasAtLeastOneKey
                                            ? 'bg-blue-600 hover:bg-blue-700 text-white hover:shadow-lg'
                                            : 'bg-gray-200 dark:bg-gray-800 text-gray-400 dark:text-gray-500 cursor-not-allowed shadow-none'
                                            }`}
                                    >
                                        Start Chatting
                                        <Check size={18} />
                                    </button>
                                </div>
                                {!hasAtLeastOneKey && (
                                    <p className="text-center text-xs text-gray-500 mt-2">
                                        You can skip this and add keys later in Settings, but the app won't work without them.
                                        <button onClick={completeOnboarding} className="ml-1 text-gray-600 dark:text-gray-400 hover:text-gray-900 dark:hover:text-white underline">Skip anyway</button>
                                    </p>
                                )}
                            </motion.div>
                        )}
                    </AnimatePresence>
                </div>
            </motion.div>
        </div>
    );
};
