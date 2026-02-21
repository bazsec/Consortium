import React from 'react';
import { Book, Zap, Flame, Settings, Eye, Globe, Code, Image as ImageIcon, Heart, Star, Scale, Sword } from 'lucide-react';

export const UserManual: React.FC = () => {
    return (
        <div className="space-y-8 max-w-3xl mx-auto">
            {/* Header */}
            <div>
                <h3 className="text-2xl font-bold text-gray-900 dark:text-white mb-2">User Manual</h3>
                <p className="text-gray-600 dark:text-gray-400">Everything you need to know to master the Consortium.</p>
            </div>

            {/* Getting Started */}
            <section className="space-y-4">
                <h4 className="text-lg font-semibold text-blue-600 dark:text-blue-400 flex items-center gap-2">
                    <Settings size={20} />
                    Getting Started
                </h4>
                <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700 space-y-3 text-sm text-gray-700 dark:text-gray-300 leading-relaxed">
                    <p>
                        <strong className="text-gray-900 dark:text-white">API Keys:</strong> To start chatting, you need to provide API keys for the models you wish to use. Go to the <span className="text-blue-600 dark:text-blue-300">API Keys</span> tab in Settings. Your keys are stored locally on your device.
                    </p>
                    <p>
                        <strong className="text-gray-900 dark:text-white">Selecting Bots:</strong> In any chat, click the <span className="text-blue-600 dark:text-blue-300">Participants</span> button (top right) to choose which bots are active. Only bots with valid API keys will appear.
                    </p>
                    <p>
                        <strong className="text-gray-900 dark:text-white">Model IDs:</strong> You can customize the specific model ID for each bot in the <span className="text-blue-600 dark:text-blue-300">Models</span> tab in Settings (e.g., switching from gpt-4o to gpt-4-turbo).
                    </p>
                </div>
            </section>

            {/* Chat Modes */}
            <section className="space-y-4">
                <h4 className="text-lg font-semibold text-purple-600 dark:text-purple-400 flex items-center gap-2">
                    <Zap size={20} />
                    Chat Modes
                </h4>
                <div className="grid gap-4 md:grid-cols-2">
                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Zap size={16} className="text-green-500 dark:text-green-400" />
                            Auto Mode
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            When enabled, bots will decide for themselves when to speak. They listen to the conversation and chime in naturally. Perfect for group discussions.
                        </p>
                    </div>

                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Star size={16} className="text-yellow-500 dark:text-yellow-400" />
                            Story Mode
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Turns the chat into a collaborative roleplay. Bots take turns advancing the narrative. The AI will even generate a unique opening scenario for you.
                        </p>
                    </div>

                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Sword size={16} className="text-purple-500 dark:text-purple-400" />
                            Adventure Mode
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            A full D&D-style experience! One bot becomes the Dungeon Master (DM) and leads you and the other bots on an epic quest, narrating the story and simulating dice rolls.
                        </p>
                    </div>

                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Flame size={16} className="text-orange-500 dark:text-orange-400" />
                            Chaos Mode
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Unleashes the bots! They become more opinionated, aggressive, and willing to roast you (and each other). Not for the faint of heart.
                        </p>
                    </div>

                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Heart size={16} className="text-red-500 dark:text-red-400" />
                            Advice Mode
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Need a listening ear? Bots switch to a supportive, therapist-like persona. They will listen, empathize, and offer gentle guidance. <span className="text-red-600 dark:text-red-300">Note:</span> Not a substitute for professional help.
                        </p>
                    </div>

                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Scale size={16} className="text-blue-500 dark:text-blue-400" />
                            Debate Mode
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Pick a topic and watch two bots duke it out! You act as the judge, listening to their arguments and rebuttals before voting for the winner.
                        </p>
                    </div>
                </div>
            </section>

            {/* Tools & Features */}
            <section className="space-y-4">
                <h4 className="text-lg font-semibold text-blue-600 dark:text-blue-400 flex items-center gap-2">
                    <Globe size={20} />
                    Tools & Features
                </h4>
                <div className="grid gap-4 md:grid-cols-2">
                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Globe size={16} className="text-gray-900 dark:text-white" />
                            Web Search
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Bots can browse the internet to find real-time information. This feature is powered by <span className="text-blue-600 dark:text-blue-300">Tavily</span>. Make sure to add your Tavily API key in Settings.
                        </p>
                    </div>

                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <ImageIcon size={16} className="text-pink-500 dark:text-pink-400" />
                            Art Library
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            A gallery of all images generated across your chats. <span className="text-yellow-600 dark:text-yellow-300">Note:</span> Images are tied to their specific chat. If you delete a chat, its images are also removed from the library.
                        </p>
                    </div>
                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <Book size={16} className="text-purple-500 dark:text-purple-400" />
                            Lore Book
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Bots automatically record important details about you and the story. These memories persist across all chats. You can manage them in the <span className="text-purple-600 dark:text-purple-300">Lore Book</span> tab.
                        </p>
                    </div>
                    <div className="bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                        <div className="flex items-center gap-2 mb-2 text-gray-900 dark:text-white font-medium">
                            <ImageIcon size={16} className="text-pink-500 dark:text-pink-400" />
                            Image Generation
                        </div>
                        <p className="text-sm text-gray-600 dark:text-gray-400">
                            Bots can generate images directly in chat. Native bots (GPT-4, Grok, Gemini) use built-in tools, while others (Claude, Llama) use <span className="text-pink-600 dark:text-pink-300">Stability AI</span> if you provide an API key.
                        </p>
                    </div>
                </div>
            </section>

            {/* Advanced Tips */}
            <section className="space-y-4">
                <h4 className="text-lg font-semibold text-green-600 dark:text-green-400 flex items-center gap-2">
                    <SparklesIcon size={20} />
                    Pro Tips
                </h4>
                <ul className="space-y-2 text-sm text-gray-700 dark:text-gray-300 bg-gray-100 dark:bg-gray-800/50 rounded-lg p-4 border border-gray-200 dark:border-gray-700">
                    <li className="flex items-start gap-2">
                        <span className="text-green-500 dark:text-green-400 mt-1">•</span>
                        <span>
                            <strong className="text-gray-900 dark:text-white">Image Generation:</strong> Ask bots to "generate an image of..." to create art. Models that don't natively support this will automatically use <span className="text-pink-600 dark:text-pink-300">Stability AI</span> (if configured).
                        </span>
                    </li>
                    <li className="flex items-start gap-2">
                        <span className="text-green-500 dark:text-green-400 mt-1">•</span>
                        <span>
                            <strong className="text-gray-900 dark:text-white">Mentions:</strong> You can direct a message to a specific bot by typing <code className="bg-gray-200 dark:bg-gray-900 px-1 rounded text-gray-800 dark:text-gray-200">@BotName</code> (e.g., "Hey @Claude, what do you think?").
                        </span>
                    </li>
                    <li className="flex items-start gap-2">
                        <span className="text-green-500 dark:text-green-400 mt-1">•</span>
                        <span>
                            <strong className="text-gray-900 dark:text-white">Lore Updates:</strong> You can toggle the visibility of "Lore Update" bubbles using the <Eye size={12} className="inline mx-1" /> icon in the header.
                        </span>
                    </li>
                    <li className="flex items-start gap-2">
                        <span className="text-green-500 dark:text-green-400 mt-1">•</span>
                        <span>
                            <strong className="text-gray-900 dark:text-white">Code Blocks:</strong> Bots can write and format code. You can easily copy code snippets using the <Code size={12} className="inline mx-1" /> copy button in the top-right of any code block.
                        </span>
                    </li>
                </ul>
            </section>


        </div >
    );
};

const SparklesIcon = ({ size, className }: { size?: number, className?: string }) => (
    <svg
        xmlns="http://www.w3.org/2000/svg"
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        className={className}
    >
        <path d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z" />
    </svg>
);
