import React, { useRef, useEffect, lazy, Suspense } from 'react';
import { sendMessageToLLM, shouldBotRespond, generateChatTitle } from '../services/llm';
import { Book, BookOpen, Eye, EyeOff, Flame, Globe, Heart, Image as ImageIcon, MessageSquare, PanelLeftOpen, PanelLeftClose, Paperclip, Scale, Scroll, Send, Sparkles, Star, Sword, Users, X, Zap, Dices, User, Search, Code, ChevronDown, Wand2 } from 'lucide-react';
import { useStore, Message } from '../store/useStore';
import { cn } from '../utils';
import { motion, AnimatePresence } from 'framer-motion';
import { getBotApiKey, getBotModelId, getBotDisplayName, BOT_METADATA } from '../services/chatUtils';
import { ChatMessageComponent } from './ChatMessage';

// Lazy load components that are conditionally rendered
const DiceRoller = lazy(() => import('./DiceRoller').then(m => ({ default: m.DiceRoller })));
const CharacterSheet = lazy(() => import('./CharacterSheet').then(m => ({ default: m.CharacterSheet })));
const CodeCanvas = lazy(() => import('./CodeCanvas').then(m => ({ default: m.CodeCanvas })));


export const ChatInterface: React.FC = () => {
    const {
        chats,
        currentChatId,
        createChat,
        addMessage,
        apiKeys,
        modelIds,
        updateChat,
        toggleAutoMode,
        toggleStoryMode,
        toggleChaosMode,
        toggleMysteryMode,
        toggleAdviceMode,
        toggleCodeMode,
        toggleBotInChat,
        userName,
        isSidebarOpen,
        toggleSidebar,
        toggleDebateMode,
        updateDebateState,
        loreBook,
        addLoreEntry,
        loreBookEnabled,
        toggleLoreBook,
        showLoreUpdates,
        toggleLoreUpdates,
        webSearchEnabled,
        toggleWebSearch,
        imageGenerationEnabled,
        toggleImageGeneration,
        toggleAdventureMode,
        editMessage,
        deleteMessagesAfter
    } = useStore();

    const availableBots = React.useMemo(() => BOT_METADATA.filter(bot => {
        const apiKey = apiKeys[bot.modelKey];
        const modelId = modelIds[bot.modelKey];
        return apiKey && apiKey.trim() !== '' && modelId && modelId.trim() !== '';
    }).map(bot => ({
        ...bot,
        name: modelIds[bot.modelKey] || bot.id
    })), [modelIds, apiKeys]);

    const [input, setInput] = React.useState('');
    const [selectedImage, setSelectedImage] = React.useState<string | null>(null);
    const [viewingImage, setViewingImage] = React.useState<string | null>(null); // For image lightbox
    const fileInputRef = useRef<HTMLInputElement>(null);
    const [typingBots, setTypingBots] = React.useState<string[]>([]);
    const [evaluatingBot, setEvaluatingBot] = React.useState<string | null>(null);
    const [showDiceRoller, setShowDiceRoller] = React.useState(false);
    const [showCharacterSheet, setShowCharacterSheet] = React.useState(false);
    const [showParticipants, setShowParticipants] = React.useState(false);
    const [editingMessageId, setEditingMessageId] = React.useState<string | null>(null);
    const [editContent, setEditContent] = React.useState('');
    const [isModesDropdownOpen, setIsModesDropdownOpen] = React.useState(false);
    const dropdownRef = useRef<HTMLDivElement>(null);

    const [codeCanvasWidth, setCodeCanvasWidth] = React.useState(50); // percentage
    const isDragging = useRef(false);

    const handleMouseDown = (e: React.MouseEvent) => {
        e.preventDefault();
        isDragging.current = true;
        document.body.style.cursor = 'col-resize';
        // Add a class to body to prevent text selection while dragging
        document.body.classList.add('select-none');
    };

    useEffect(() => {
        const handleMouseMove = (e: MouseEvent) => {
            if (!isDragging.current) return;
            // Calculate width as percentage of window width from the right side
            const newWidth = ((window.innerWidth - e.clientX) / window.innerWidth) * 100;
            if (newWidth >= 20 && newWidth <= 80) {
                setCodeCanvasWidth(newWidth);
            }
        };

        const handleMouseUp = () => {
            if (isDragging.current) {
                isDragging.current = false;
                document.body.style.cursor = 'default';
                document.body.classList.remove('select-none');
            }
        };

        document.addEventListener('mousemove', handleMouseMove);
        document.addEventListener('mouseup', handleMouseUp);

        return () => {
            document.removeEventListener('mousemove', handleMouseMove);
            document.removeEventListener('mouseup', handleMouseUp);
        };
    }, []);

    // Close dropdown when clicking outside
    useEffect(() => {
        function handleClickOutside(event: MouseEvent) {
            if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
                setIsModesDropdownOpen(false);
            }
        }
        document.addEventListener("mousedown", handleClickOutside);
        return () => {
            document.removeEventListener("mousedown", handleClickOutside);
        };
    }, []);
    const [isProcessing] = React.useState(false); // Added isProcessing state
    const [notification, setNotification] = React.useState<{ message: string; type: 'success' | 'info' } | null>(null);
    const messagesEndRef = useRef<HTMLDivElement>(null);
    const autoModeTimeoutRef = useRef<NodeJS.Timeout | null>(null);

    const showNotification = (message: string, type: 'success' | 'info' = 'success') => {
        setNotification({ message, type });
        setTimeout(() => setNotification(null), 3000);
    };

    const currentChat = chats.find(c => c.id === currentChatId);

    const [isAtBottom, setIsAtBottom] = React.useState(true);
    const scrollContainerRef = useRef<HTMLDivElement>(null);

    const scrollToBottom = () => {
        messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
    };

    const handleScroll = () => {
        if (!scrollContainerRef.current) return;
        const { scrollTop, scrollHeight, clientHeight } = scrollContainerRef.current;
        const isBottom = Math.abs(scrollHeight - scrollTop - clientHeight) < 50; // 50px threshold
        setIsAtBottom(isBottom);
    };

    // Debate Mode Logic
    useEffect(() => {
        if (!currentChat?.debateMode || !currentChat?.debateState?.isActive || !currentChatId) return;

        const state = currentChat.debateState;
        const lastMessage = currentChat.messages[currentChat.messages.length - 1];

        // If the last message was from the current turn bot, advance the state
        if (lastMessage && lastMessage.role === 'assistant' && lastMessage.model === state.currentTurn) {
            let nextRound = state.round;
            let nextTurn = null;
            let systemPrompt = '';

            if (state.round === 1) { // Opening
                if (state.currentTurn === state.botId1) {
                    nextTurn = state.botId2;
                    systemPrompt = `SYSTEM: ${availableBots.find(b => b.id === state.botId2)?.displayName}, please make your opening statement supporting "${state.bot2Position}".`;
                } else {
                    nextRound = 2;
                    nextTurn = state.botId1;
                    systemPrompt = `SYSTEM: Round 2: Rebuttal. ${availableBots.find(b => b.id === state.botId1)?.displayName}, please rebut the opponent's arguments and defend "${state.bot1Position}".`;
                }
            } else if (state.round === 2) { // Rebuttal
                if (state.currentTurn === state.botId1) {
                    nextTurn = state.botId2;
                    systemPrompt = `SYSTEM: ${availableBots.find(b => b.id === state.botId2)?.displayName}, please rebut the proponent's arguments and defend "${state.bot2Position}".`;
                } else {
                    nextRound = 3;
                    nextTurn = state.botId1;
                    systemPrompt = `SYSTEM: Round 3: Closing Arguments. ${availableBots.find(b => b.id === state.botId1)?.displayName}, please make your closing statement for "${state.bot1Position}".`;
                }
            } else if (state.round === 3) { // Closing
                if (state.currentTurn === state.botId1) {
                    nextTurn = state.botId2;
                    systemPrompt = `SYSTEM: ${availableBots.find(b => b.id === state.botId2)?.displayName}, please make your closing statement for "${state.bot2Position}".`;
                } else {
                    nextRound = 4; // Voting
                    nextTurn = null;
                    systemPrompt = `SYSTEM: The debate on "${state.topic}" has concluded. Spectators, please cast your votes. Rate the winner (1-10) based on who argued best for their position ("${state.bot1Position}" vs "${state.bot2Position}") and explain why.`;
                }
            }

            if (nextRound === 4 && state.round !== 4) {
                // Trigger Voting
                updateDebateState(currentChatId, { round: 4, currentTurn: null });
                const voteMessage: Message = {
                    id: crypto.randomUUID(),
                    role: 'user',
                    content: systemPrompt,
                    timestamp: Date.now(),
                    model: 'system',
                    isLoreUpdate: false
                };
                addMessage(currentChatId, voteMessage);

                // Trigger all other bots to vote
                const judges = currentChat.enabledBots.filter(id => id !== state.botId1 && id !== state.botId2);
                judges.forEach(judgeId => {
                    const apiKey = getBotApiKey(judgeId, apiKeys as Record<string, string>);
                    const modelId = getBotModelId(judgeId, modelIds as Record<string, string | undefined>) || '';

                    setTimeout(() => {
                        sendMessageToLLM(
                            judgeId,
                            [...currentChat.messages, voteMessage],
                            apiKey,
                            modelId,
                            userName || 'User',
                            apiKeys.tavily,
                            false,
                            loreBookEnabled ? loreBook : undefined,
                            false,
                            useStore.getState().userBio,
                            useStore.getState().webSearchEnabled,
                            false,
                            apiKeys.stability,
                            useStore.getState().imageGenerationEnabled,
                            false, // adventureMode
                            false, // isDM
                            undefined, // characterData
                            false, // mysteryMode
                            false // codeMode
                        ).then(response => {
                            if (response) {
                                const botMessage: Message = {
                                    id: crypto.randomUUID(),
                                    role: 'assistant',
                                    content: response.content,
                                    model: judgeId,
                                    timestamp: Date.now(),
                                    usedStabilityAI: response.usedStabilityAI
                                };
                                addMessage(currentChatId, botMessage);
                            }
                        });
                    }, 1000 + Math.random() * 2000); // Stagger votes slightly
                });

                updateDebateState(currentChatId, { round: 5 }); // Finished
            } else if (nextTurn) {
                updateDebateState(currentChatId, { round: nextRound, currentTurn: nextTurn });

                const promptMsg: Message = {
                    id: crypto.randomUUID(),
                    role: 'user',
                    content: systemPrompt,
                    timestamp: Date.now(),
                    model: 'system',
                    isLoreUpdate: false
                };
                addMessage(currentChatId, promptMsg);

                const apiKey = getBotApiKey(nextTurn, apiKeys as Record<string, string>);
                const modelId = getBotModelId(nextTurn, modelIds as Record<string, string | undefined>) || '';

                setTimeout(() => {
                    sendMessageToLLM(
                        nextTurn!,
                        [...currentChat.messages, promptMsg],
                        apiKey,
                        modelId,
                        userName || 'User',
                        apiKeys.tavily,
                        false,
                        loreBookEnabled ? loreBook : undefined,
                        false,
                        useStore.getState().userBio,
                        useStore.getState().webSearchEnabled,
                        false,
                        apiKeys.stability,
                        useStore.getState().imageGenerationEnabled,
                        false, // adventureMode
                        false, // isDM
                        undefined, // characterData
                        false, // mysteryMode
                        false // codeMode
                    ).then(response => {
                        if (response) {
                            const botMessage: Message = {
                                id: crypto.randomUUID(),
                                role: 'assistant',
                                content: response.content,
                                model: nextTurn!,
                                timestamp: Date.now(),
                                imageUrl: response.imageUrl,
                                webSearchQuery: response.webSearchQuery,
                                usedStabilityAI: response.usedStabilityAI
                            };
                            addMessage(currentChatId, botMessage);
                        }
                    });
                }, 1000);
            }
        }
    }, [currentChat, currentChatId, availableBots, apiKeys, modelIds, userName, loreBookEnabled, loreBook, addMessage, updateDebateState]);

    // Auto-scroll to bottom only if user was already at bottom
    useEffect(() => {
        if (isAtBottom) {
            scrollToBottom();
        }
    }, [currentChat?.messages, isAtBottom, typingBots]); // Added typingBots to scroll dependencies

    // Auto-Rename Chat
    useEffect(() => {
        const autoRename = async () => {
            if (currentChat && currentChat.title === 'New Chat' && currentChat.messages.length >= 2 && apiKeys.gemini) {
                // Use Gemini for renaming as it's the default we set up in llm.ts
                const newTitle = await generateChatTitle(currentChat.messages, apiKeys.gemini);
                if (newTitle && newTitle !== 'New Chat') {
                    updateChat(currentChat.id, { title: newTitle });
                }
            }
        };
        autoRename();
    }, [currentChat?.messages.length, currentChat?.id, apiKeys.gemini, currentChat?.title, updateChat]); // Added dependencies for autoRename

    // Auto Mode Logic
    useEffect(() => {
        if ((!currentChat?.autoMode && !currentChat?.chaosMode) || isProcessing) return;

        const lastMessage = currentChat.messages[currentChat.messages.length - 1];
        if (!lastMessage) return;

        // Prevent infinite loops or too fast responses
        if (autoModeTimeoutRef.current) clearTimeout(autoModeTimeoutRef.current);

        // If the last message was from a bot, we need to give others a chance to respond
        // But we shouldn't trigger if we just started typing (handled by typingBots check in loop)

        const evaluateResponses = async () => {
            if (typingBots.length > 0) return;

            const enabledBots = currentChat.enabledBots;
            const lastSpeaker = lastMessage.role === 'user' ? 'User' : lastMessage.model;

            // Filter eligible bots (exclude last speaker)
            const eligibleBots = enabledBots.filter(botId => botId !== lastSpeaker);

            if (eligibleBots.length === 0) return;

            // Show "Evaluating..." state (just pick the first one for UI feedback or a generic state if we had one)
            setEvaluatingBot(eligibleBots[0]);

            try {
                // ADVENTURE MODE LOGIC
                if (currentChat.adventureMode && currentChat.dmBotId) {
                    const dmId = currentChat.dmBotId;
                    const isDMTurn = lastSpeaker !== dmId; // If last speaker was NOT DM, it's DM's turn. If last speaker WAS DM, it's players' turn.

                    let respondingBots: string[] = [];

                    if (isDMTurn) {
                        // DM responds to players
                        if (enabledBots.includes(dmId)) {
                            respondingBots = [dmId];
                        }
                    } else {
                        // Players respond to DM
                        // In Adventure Mode, we might want to let the User respond first, or have bots chime in.
                        // For now, let's have a random player bot respond if the user hasn't.
                        // But wait, evaluateResponses runs *after* user message too.
                        // If last speaker was DM, then it's Player turn.
                        // We should probably NOT auto-respond immediately for players to give User a chance, 
                        // UNLESS we want a lively party banter.
                        // Let's pick 1 random player bot to react to the DM's narration.
                        const playerBots = enabledBots.filter(b => b !== dmId);
                        if (playerBots.length > 0) {
                            const randomPlayer = playerBots[Math.floor(Math.random() * playerBots.length)];
                            respondingBots = [randomPlayer];
                        }
                    }

                    if (respondingBots.length === 0) {
                        setEvaluatingBot(null);
                        return;
                    }

                    setTypingBots(respondingBots);

                    const responsePromises = respondingBots.map(async (botId) => {
                        try {
                            const apiKey = getBotApiKey(botId, apiKeys as Record<string, string>);
                            const modelId = getBotModelId(botId, modelIds as Record<string, string | undefined>) || '';

                            // We need to omit the `isDM` parameter from `sendMessageToLLM` calls to fix the TS error, because it was removed from the API
                            const response = await sendMessageToLLM(botId, currentChat.messages, apiKey, modelId, userName || 'User', apiKeys.tavily, currentChat.chaosMode, loreBookEnabled ? loreBook : undefined, currentChat.storyMode, useStore.getState().userBio, useStore.getState().webSearchEnabled, currentChat.adviceMode, apiKeys.stability, useStore.getState().imageGenerationEnabled, currentChat.adventureMode, false, currentChat.characterData, currentChat.mysteryMode, currentChat.codeMode);

                            setTypingBots(prev => prev.filter(id => id !== botId));

                            if (response.codeFiles && response.codeFiles.length > 0) {
                                response.codeFiles.forEach(file => {
                                    useStore.getState().updateCodeFile(currentChatId!, file.name, file.content, file.language);
                                });
                            }

                            if (response.content.trim() === '[SILENCE]') return;

                            const botMessage: Message = {
                                id: crypto.randomUUID(), // Assuming safeUUID is crypto.randomUUID() or similar
                                role: 'assistant',
                                content: response.error ? `⚠️ ${response.error}` : response.content,
                                model: botId,
                                timestamp: Date.now(),
                                imageUrl: response.imageUrl,
                                webSearchQuery: response.webSearchQuery,
                                usedStabilityAI: response.usedStabilityAI
                            };
                            if (currentChatId) {
                                addMessage(currentChatId, botMessage);
                            }
                        } catch (error) {
                            console.error(`Error from ${botId}:`, error);
                            setTypingBots(prev => prev.filter(id => id !== botId));
                        }
                    });

                    await Promise.all(responsePromises);
                    setTypingBots([]);
                    setEvaluatingBot(null);
                    return;
                }

                // Run decision checks in PARALLEL to speed up response time
                const decisionPromises = eligibleBots.map(async (botId) => {
                    const apiKey = getBotApiKey(botId, apiKeys as Record<string, string>);
                    const modelId = getBotModelId(botId, modelIds as Record<string, string | undefined>) || '';

                    try {
                        const should = await shouldBotRespond(botId, currentChat.messages, apiKey, modelId, userName || 'User', currentChat.chaosMode, useStore.getState().userBio, currentChat.mysteryMode, currentChat.codeMode);
                        return { botId, should, apiKey, modelId };
                    } catch (e) {
                        return { botId, should: false, apiKey: '', modelId: undefined };
                    }
                });

                const results = await Promise.all(decisionPromises);
                const willingBots = results.filter(r => r.should);



                if (willingBots.length > 0) {
                    // Pick a random winner from those who want to speak
                    const winner = willingBots[Math.floor(Math.random() * willingBots.length)];



                    setEvaluatingBot(null);
                    setTypingBots([winner.botId]);

                    // Generate response
                    const response = await sendMessageToLLM(winner.botId, currentChat.messages, winner.apiKey, winner.modelId, userName || 'User', apiKeys.tavily, currentChat.chaosMode, loreBookEnabled ? loreBook : undefined, currentChat.storyMode, useStore.getState().userBio, useStore.getState().webSearchEnabled, currentChat.adviceMode, apiKeys.stability, useStore.getState().imageGenerationEnabled, currentChat.adventureMode, false, currentChat.characterData, currentChat.mysteryMode, currentChat.codeMode);

                    if (response.codeFiles && response.codeFiles.length > 0) {
                        response.codeFiles.forEach(file => {
                            useStore.getState().updateCodeFile(currentChatId!, file.name, file.content, file.language);
                        });
                    }

                    const botMessage: Message = {
                        id: crypto.randomUUID(),
                        role: 'assistant',
                        content: response.error ? `⚠️ ${response.error}` : response.content,
                        model: winner.botId,
                        timestamp: Date.now(),
                        imageUrl: response.imageUrl,
                        webSearchQuery: response.webSearchQuery,
                        usedStabilityAI: response.usedStabilityAI
                    };
                    if (currentChatId) {
                        addMessage(currentChatId, botMessage);

                        // Handle lore if present
                        // Handle lore if present
                        if (loreBookEnabled && response.loreContent && response.loreAuthor) {
                            addLoreEntry(response.loreContent, response.loreAuthor, currentChatId);
                            showNotification(`✨ ${getBotDisplayName(response.loreAuthor)} added to Lore Book!`);

                            // Add Lore Update Message (Thought Bubble)
                            const loreMessage: Message = {
                                id: crypto.randomUUID(),
                                role: 'assistant',
                                content: response.loreContent,
                                model: response.loreAuthor,
                                timestamp: Date.now(),
                                isLoreUpdate: true
                            };
                            addMessage(currentChatId, loreMessage);
                        }
                    }
                    setTypingBots([]);
                }
            } catch (error) {
                console.error("Error in auto mode evaluation:", error);
            }
        };

        // Small delay before evaluation starts to feel natural
        autoModeTimeoutRef.current = setTimeout(evaluateResponses, 500);

        return () => {
            if (autoModeTimeoutRef.current) clearTimeout(autoModeTimeoutRef.current);
        };
    }, [currentChat?.messages, currentChat?.autoMode, currentChat?.chaosMode, currentChatId, typingBots, userName, apiKeys, modelIds]);

    // Story Mode Logic
    useEffect(() => {
        if (!currentChat?.storyMode || isProcessing) return;

        const lastMessage = currentChat.messages[currentChat.messages.length - 1];
        if (!lastMessage) return;

        if (autoModeTimeoutRef.current) clearTimeout(autoModeTimeoutRef.current);

        if (typingBots.length > 0) return;

        const continueStory = async () => {
            const enabledBots = currentChat.enabledBots;
            const lastSpeaker = lastMessage.role === 'user' ? 'User' : lastMessage.model;

            // Filter eligible bots (exclude last speaker)
            const eligibleBots = enabledBots.filter(botId => botId !== lastSpeaker);

            if (eligibleBots.length === 0) return;

            // Pick a random next writer
            const winnerId = eligibleBots[Math.floor(Math.random() * eligibleBots.length)];

            setEvaluatingBot(winnerId); // Show who is thinking

            const apiKey = apiKeys[winnerId === 'gpt-4' ? 'openai' : winnerId === 'claude-3' ? 'anthropic' : winnerId === 'llama' ? 'together' : winnerId as keyof typeof apiKeys] || '';
            const modelId = modelIds[winnerId === 'gpt-4' ? 'openai' : winnerId === 'claude-3' ? 'anthropic' : winnerId === 'llama' ? 'together' : winnerId as keyof typeof modelIds];

            setTypingBots([winnerId]);
            setEvaluatingBot(null);

            try {
                // Pass isStoryMode = true
                const response = await sendMessageToLLM(winnerId, currentChat.messages, apiKey, modelId, userName || 'User', apiKeys.tavily, false, loreBookEnabled ? loreBook : undefined, true, useStore.getState().userBio, useStore.getState().webSearchEnabled, currentChat.adviceMode, apiKeys.stability, useStore.getState().imageGenerationEnabled, currentChat.adventureMode, false, currentChat.characterData, currentChat.mysteryMode, currentChat.codeMode);

                if (response.codeFiles && response.codeFiles.length > 0) {
                    response.codeFiles.forEach(file => {
                        useStore.getState().updateCodeFile(currentChatId!, file.name, file.content, file.language);
                    });
                }

                const botMessage: Message = {
                    id: crypto.randomUUID(),
                    role: 'assistant',
                    content: response.error ? `⚠️ ${response.error}` : response.content,
                    model: winnerId,
                    timestamp: Date.now(),
                    imageUrl: response.imageUrl,
                    webSearchQuery: response.webSearchQuery,
                    usedStabilityAI: response.usedStabilityAI
                };

                if (currentChatId) {
                    addMessage(currentChatId, botMessage);

                    if (loreBookEnabled && response.loreContent && response.loreAuthor) {
                        addLoreEntry(response.loreContent, response.loreAuthor, currentChatId);
                        showNotification(`✨ ${getBotDisplayName(response.loreAuthor)} added to Lore Book!`);

                        // Add Lore Update Message (Thought Bubble)
                        const loreMessage: Message = {
                            id: crypto.randomUUID(),
                            role: 'assistant',
                            content: response.loreContent,
                            model: response.loreAuthor,
                            timestamp: Date.now(),
                            isLoreUpdate: true
                        };
                        addMessage(currentChatId, loreMessage);
                    }
                }
            } catch (error) {
                console.error("Error in story mode:", error);
            }
            setTypingBots([]);
        };

        const isLastMessageFromBot = lastMessage.role === 'assistant';
        const delay = isLastMessageFromBot ? 20000 : 2000; // 20s delay after bot, 2s after user

        autoModeTimeoutRef.current = setTimeout(continueStory, delay);

        return () => {
            if (autoModeTimeoutRef.current) clearTimeout(autoModeTimeoutRef.current);
        };
    }, [currentChat?.messages, currentChat?.storyMode, currentChatId, typingBots, userName, apiKeys, modelIds]);

    // Chaos Mode Kickstart
    useEffect(() => {
        if (currentChat?.chaosMode && !isProcessing && typingBots.length === 0 && currentChat.enabledBots.length > 0) {
            // If we just turned on Chaos Mode and nothing is happening, kick it off
            // Or if the conversation died down
            const lastMessage = currentChat.messages[currentChat.messages.length - 1];
            const timeSinceLastMessage = lastMessage ? Date.now() - lastMessage.timestamp : Infinity;

            if (timeSinceLastMessage > 3000 || !lastMessage) {
                // Trigger a random bot to start roasting
                const randomBot = currentChat.enabledBots[Math.floor(Math.random() * currentChat.enabledBots.length)];
                setTypingBots([randomBot]);

                const apiKey = apiKeys[randomBot === 'gpt-4' ? 'openai' : randomBot === 'claude-3' ? 'anthropic' : randomBot === 'llama' ? 'together' : randomBot as keyof typeof apiKeys] || '';
                const modelId = modelIds[randomBot === 'gpt-4' ? 'openai' : randomBot === 'claude-3' ? 'anthropic' : randomBot === 'llama' ? 'together' : randomBot as keyof typeof modelIds];

                sendMessageToLLM(randomBot, currentChat.messages, apiKey, modelId, userName || 'User', apiKeys.tavily, currentChat.chaosMode, loreBookEnabled ? loreBook : undefined, currentChat.storyMode, useStore.getState().userBio, useStore.getState().webSearchEnabled, currentChat.adviceMode, apiKeys.stability, useStore.getState().imageGenerationEnabled, currentChat.adventureMode, false, currentChat.characterData, currentChat.mysteryMode, currentChat.codeMode)
                    .then(response => {
                        if (response.codeFiles && response.codeFiles.length > 0) {
                            response.codeFiles.forEach(file => {
                                useStore.getState().updateCodeFile(currentChatId!, file.name, file.content, file.language);
                            });
                        }

                        const botMessage: Message = {
                            id: crypto.randomUUID(),
                            role: 'assistant',
                            content: response.error ? `⚠️ ${response.error}` : response.content,
                            model: randomBot,
                            timestamp: Date.now(),
                            imageUrl: response.imageUrl,
                            usedStabilityAI: response.usedStabilityAI
                        };
                        if (currentChatId) {
                            addMessage(currentChatId, botMessage);

                            // Handle lore if present (Chaos Mode)
                            if (loreBookEnabled && response.loreContent && response.loreAuthor) {
                                addLoreEntry(response.loreContent, response.loreAuthor, currentChatId);
                                showNotification(`✨ ${getBotDisplayName(response.loreAuthor)} added to Lore Book!`);
                                const loreMessage: Message = {
                                    id: crypto.randomUUID(),
                                    role: 'assistant',
                                    content: response.loreContent,
                                    model: response.loreAuthor,
                                    timestamp: Date.now(),
                                    isLoreUpdate: true
                                };
                                addMessage(currentChatId, loreMessage);
                            }
                        }
                        setTypingBots([]);
                    });
            }
        }
    }, [currentChat?.chaosMode, currentChat?.messages.length]);

    const handleImageSelect = (e: React.ChangeEvent<HTMLInputElement>) => {
        const file = e.target.files?.[0];
        if (file) {
            // Basic size check (e.g. warn if > 5MB initially)
            if (file.size > 5 * 1024 * 1024) {
                alert("Image is too large. Please select an image under 5MB.");
                return;
            }

            const reader = new FileReader();
            reader.onload = (event) => {
                const img = new Image();
                img.onload = () => {
                    const canvas = document.createElement('canvas');
                    let width = img.width;
                    let height = img.height;
                    const MAX_WIDTH = 800;
                    const MAX_HEIGHT = 800;

                    if (width > height) {
                        if (width > MAX_WIDTH) {
                            height *= MAX_WIDTH / width;
                            width = MAX_WIDTH;
                        }
                    } else {
                        if (height > MAX_HEIGHT) {
                            width *= MAX_HEIGHT / height;
                            height = MAX_HEIGHT;
                        }
                    }

                    canvas.width = width;
                    canvas.height = height;
                    const ctx = canvas.getContext('2d');
                    ctx?.drawImage(img, 0, 0, width, height);

                    // Compress to JPEG with 0.6 quality
                    const dataUrl = canvas.toDataURL('image/jpeg', 0.6);
                    setSelectedImage(dataUrl);
                };
                img.src = event.target?.result as string;
            };
            reader.readAsDataURL(file);
        }
    };

    const safeUUID = () => {
        if (typeof crypto !== 'undefined' && crypto.randomUUID) {
            return crypto.randomUUID();
        }
        return Date.now().toString(36) + Math.random().toString(36).substring(2);
    };

    const handleToggleAdviceMode = async (chatId: string) => {
        if (!currentChat) return;

        const isEnabling = !currentChat.adviceMode;
        toggleAdviceMode(chatId);

        if (isEnabling) {
            // Pick a random enabled bot
            const enabledBots = currentChat.enabledBots;
            if (enabledBots.length === 0) return;

            const randomBotId = enabledBots[Math.floor(Math.random() * enabledBots.length)];

            // Set typing indicator
            setTypingBots(prev => [...prev, randomBotId]);

            try {
                const apiKey = apiKeys[randomBotId === 'gpt-4' ? 'openai' : randomBotId === 'claude-3' ? 'anthropic' : randomBotId === 'llama' ? 'together' : randomBotId as keyof typeof apiKeys] || '';
                const modelId = modelIds[randomBotId === 'gpt-4' ? 'openai' : randomBotId === 'claude-3' ? 'anthropic' : randomBotId === 'llama' ? 'together' : randomBotId as keyof typeof modelIds];

                // Construct prompt messages
                const triggerMessage: Message = {
                    id: 'system-trigger',
                    role: 'user',
                    content: "[SYSTEM: Advice Mode Activated. Please introduce yourself as a supportive therapist and ask the user how they are feeling today. Keep it brief and warm.]",
                    model: 'system',
                    timestamp: Date.now()
                };

                const response = await sendMessageToLLM(
                    randomBotId,
                    [...currentChat.messages, triggerMessage],
                    apiKey,
                    modelId,
                    userName || 'User',
                    apiKeys.tavily,
                    false, // chaosMode
                    loreBookEnabled ? loreBook : undefined,
                    false, // storyMode
                    useStore.getState().userBio,
                    useStore.getState().webSearchEnabled,
                    currentChat.adviceMode, // Pass currentChat.adviceMode
                    apiKeys.stability,
                    useStore.getState().imageGenerationEnabled,
                    currentChat.adventureMode, false, currentChat.characterData,
                    currentChat.mysteryMode,
                    currentChat.codeMode
                );

                setTypingBots(prev => prev.filter(id => id !== randomBotId));

                if (response.codeFiles && response.codeFiles.length > 0) {
                    response.codeFiles.forEach(file => {
                        useStore.getState().updateCodeFile(currentChatId!, file.name, file.content, file.language);
                    });
                }

                if (response.content.trim() === '[SILENCE]') return;

                const botMessage: Message = {
                    id: safeUUID(),
                    role: 'assistant',
                    content: response.error ? `⚠️ ${response.error}` : response.content,
                    model: randomBotId,
                    timestamp: Date.now(),
                    imageUrl: response.imageUrl,
                    webSearchQuery: response.webSearchQuery,
                    usedStabilityAI: response.usedStabilityAI
                };

                addMessage(chatId, botMessage);

            } catch (error) {
                console.error("Error in Advice Mode starter:", error);
                setTypingBots(prev => prev.filter(id => id !== randomBotId));
            }
        }
    };

    const handleToggleDebateMode = (chatId: string) => {
        if (!currentChat) return;
        toggleDebateMode(chatId);
    };

    const handleSend = async (e?: React.FormEvent) => {

        if (e) e.preventDefault();

        // Capture values immediately
        const content = input.trim();
        const image = selectedImage;

        if ((!content && !image) || !currentChatId || !currentChat) {

            return;
        }



        // Clear UI state immediately to prevent double sends and fix persistence
        setInput('');
        setSelectedImage(null);
        if (fileInputRef.current) {
            fileInputRef.current.value = '';
        }

        const userMessage: Message = {
            id: safeUUID(),
            role: 'user',
            content: content,
            model: 'user',
            timestamp: Date.now(),
            imageUrl: image || undefined
        };

        try {
            // Add message to store
            try {
                addMessage(currentChatId, userMessage);
            } catch (err: any) {
                if (err.name === 'QuotaExceededError' || err.message?.includes('quota')) {
                    alert("Storage limit reached. Your message was sent but may not be saved. Please delete some old chats.");

                    // Check if message was added to store despite error (in-memory update succeeded)
                    const chat = useStore.getState().chats.find(c => c.id === currentChatId);
                    const messageAdded = chat?.messages.some(m => m.id === userMessage.id);

                    if (!messageAdded) {
                        // Only restore if NOT added
                        setInput(content);
                        setSelectedImage(image);
                    }
                    return;
                }
                throw err;
            }

            // If Auto Mode is ON, the useEffect will handle the rest.
            // If Auto Mode is OFF, we trigger decision logic for all enabled bots

            if (!currentChat.autoMode) {
                const enabledBots = currentChat.enabledBots;

                if (enabledBots.length > 0) {
                    setEvaluatingBot(enabledBots[0]);
                }

                // Check which bots want to respond
                const decisionPromises = enabledBots.map(async (botId) => {
                    try {
                        const apiKey = getBotApiKey(botId, apiKeys as Record<string, string>);
                        const modelId = getBotModelId(botId, modelIds as Record<string, string | undefined>) || '';

                        const should = await shouldBotRespond(botId, [...currentChat.messages, userMessage], apiKey, modelId, userName || 'User', currentChat.chaosMode, useStore.getState().userBio, currentChat.mysteryMode, currentChat.codeMode);


                        if (should) {
                            setTypingBots(prev => [...prev, botId]);
                            try {

                                const response = await sendMessageToLLM(botId, [...currentChat.messages, userMessage], apiKey, modelId, userName || 'User', apiKeys.tavily, currentChat.chaosMode, loreBookEnabled ? loreBook : undefined, currentChat.storyMode, useStore.getState().userBio, useStore.getState().webSearchEnabled, currentChat.adviceMode, apiKeys.stability, useStore.getState().imageGenerationEnabled, currentChat.adventureMode, false, currentChat.characterData, currentChat.mysteryMode, currentChat.codeMode);


                                setTypingBots(prev => prev.filter(id => id !== botId));

                                if (response.codeFiles && response.codeFiles.length > 0) {
                                    response.codeFiles.forEach(file => {
                                        useStore.getState().updateCodeFile(currentChatId!, file.name, file.content, file.language);
                                    });
                                }

                                if (response.content.trim() === '[SILENCE]') return;

                                const botMessage: Message = {
                                    id: safeUUID(),
                                    role: 'assistant',
                                    content: response.error ? `⚠️ ${response.error}` : response.content,
                                    model: botId,
                                    timestamp: Date.now(),
                                    imageUrl: response.imageUrl,
                                    webSearchQuery: response.webSearchQuery,
                                    usedStabilityAI: response.usedStabilityAI
                                };
                                if (currentChatId) {
                                    addMessage(currentChatId, botMessage);

                                    // Handle lore if present
                                    if (loreBookEnabled && response.loreContent && response.loreAuthor) {
                                        addLoreEntry(response.loreContent, response.loreAuthor, currentChatId);
                                        showNotification(`✨ ${getBotDisplayName(response.loreAuthor)} added to Lore Book!`);

                                        // Add Lore Update Message (Thought Bubble)
                                        const loreMessage: Message = {
                                            id: safeUUID(),
                                            role: 'assistant',
                                            content: response.loreContent,
                                            model: response.loreAuthor,
                                            timestamp: Date.now(),
                                            isLoreUpdate: true
                                        };
                                        addMessage(currentChatId, loreMessage);
                                        addMessage(currentChatId, loreMessage);
                                    }
                                }
                            } catch (error) {
                                console.error(`Error from ${botId}:`, error);
                                setTypingBots(prev => prev.filter(id => id !== botId));
                            }
                        }
                    } catch (error) {
                        console.error("Error in decision loop:", error);
                    }
                });

                // Clear evaluating bot once all decisions are made
                try {
                    await Promise.all(decisionPromises);
                } finally {
                    setEvaluatingBot(null);
                }
            } else {
                // If Auto Mode is ON, the useEffect handles it, but we might reach here if we just sent a message.
                // We should ensure evaluatingBot is cleared if auto mode handles it entirely async.
            }
        } catch (error) {
            console.error("Error in handleSend:", error);
        }
    };

    const handleStartEdit = (message: Message) => {
        setEditingMessageId(message.id);
        setEditContent(message.content);
    };


    const handleCancelEdit = () => {
        setEditingMessageId(null);
        setEditContent('');
    };


    const handleSaveEdit = async () => {
        if (!editingMessageId || !currentChatId || !currentChat) return;

        // 1. Update the message content
        editMessage(currentChatId, editingMessageId, editContent);

        // 2. Delete all messages after this one
        deleteMessagesAfter(currentChatId, editingMessageId);

        setEditingMessageId(null);
        setEditContent('');

        // 3. Trigger bot response logic
        // We fetch the fresh state immediately
        const updatedChat = useStore.getState().chats.find(c => c.id === currentChatId);
        if (!updatedChat) return;

        if (!updatedChat.autoMode) {
            const enabledBots = updatedChat.enabledBots;

            if (enabledBots.length > 0) {
                setEvaluatingBot(enabledBots[0]);
            }

            // Check which bots want to respond
            const decisionPromises = enabledBots.map(async (botId) => {
                try {
                    const apiKey = getBotApiKey(botId, apiKeys as Record<string, string>);
                    const modelId = getBotModelId(botId, modelIds as Record<string, string | undefined>) || '';

                    const should = await shouldBotRespond(botId, currentChat.messages, apiKey, modelId, userName || 'User', currentChat.chaosMode, useStore.getState().userBio, currentChat.mysteryMode, currentChat.codeMode);

                    if (should) {
                        setTypingBots(prev => [...prev, botId]);
                        try {
                            const response = await sendMessageToLLM(botId, updatedChat.messages, apiKey, modelId, userName || 'User', apiKeys.tavily, updatedChat.chaosMode, loreBookEnabled ? loreBook : undefined, updatedChat.storyMode, useStore.getState().userBio, useStore.getState().webSearchEnabled, updatedChat.adviceMode, apiKeys.stability, useStore.getState().imageGenerationEnabled, updatedChat.adventureMode, false, undefined, updatedChat.mysteryMode, updatedChat.codeMode);

                            setTypingBots(prev => prev.filter(id => id !== botId));

                            if (response.content.trim() === '[SILENCE]') return;

                            const botMessage: Message = {
                                id: safeUUID(),
                                role: 'assistant',
                                content: response.error ? `⚠️ ${response.error}` : response.content,
                                model: botId,
                                timestamp: Date.now(),
                                imageUrl: response.imageUrl,
                                webSearchQuery: response.webSearchQuery,
                                usedStabilityAI: response.usedStabilityAI
                            };
                            if (currentChatId) {
                                addMessage(currentChatId, botMessage);

                                // Handle lore if present
                                if (loreBookEnabled && response.loreContent && response.loreAuthor) {
                                    addLoreEntry(response.loreContent, response.loreAuthor, currentChatId);
                                    showNotification(`✨ ${getBotDisplayName(response.loreAuthor)} added to Lore Book!`);

                                    // Add Lore Update Message (Thought Bubble)
                                    const loreMessage: Message = {
                                        id: safeUUID(),
                                        role: 'assistant',
                                        content: response.loreContent,
                                        model: response.loreAuthor,
                                        timestamp: Date.now(),
                                        isLoreUpdate: true
                                    };
                                    addMessage(currentChatId, loreMessage);
                                }
                            }
                        } catch (error) {
                            console.error(`Error from ${botId}:`, error);
                            setTypingBots(prev => prev.filter(id => id !== botId));
                        }
                    }
                } catch (error) {
                    console.error(`Error with decision promise for bot ${botId}:`, error);
                }
            });

            try {
                await Promise.all(decisionPromises);
            } finally {
                setEvaluatingBot(null);
            }
        }
    };

    const handleToggleAdventureMode = async (chatId: string) => {

        if (!currentChat) {
            console.error("No current chat found!");
            return;
        }

        const isEnabling = !currentChat.adventureMode;


        // 1. Pick a DM if enabling
        let dmBotId: string | undefined = undefined;
        if (isEnabling) {
            const enabledBots = currentChat.enabledBots;
            if (enabledBots.length > 0) {
                dmBotId = enabledBots[Math.floor(Math.random() * enabledBots.length)];

            } else {
                console.warn("No bots enabled to be DM!");
            }
        }

        // 2. Update state immediately
        toggleAdventureMode(chatId, dmBotId);

        // 3. Trigger DM intro if enabling
        if (isEnabling && dmBotId) {
            setEvaluatingBot(dmBotId);
            setTypingBots([dmBotId]);

            try {
                // System prompt to kick off the adventure
                const promptMessage: Message = {
                    id: 'system-prompt',
                    role: 'user',
                    content: "You are the Dungeon Master. Start a new adventure! Briefly describe the setting and the premise of the campaign to set the mood. Then, ask the players (including the user) to introduce their characters (Name, Race, Class). Do NOT start the action yet; wait for everyone to introduce themselves.",
                    model: 'System',
                    timestamp: Date.now()
                };

                const apiKey = apiKeys[dmBotId === 'gpt-4' ? 'openai' : dmBotId === 'claude-3' ? 'anthropic' : dmBotId === 'llama' ? 'together' : dmBotId as keyof typeof apiKeys] || '';
                const modelId = modelIds[dmBotId === 'gpt-4' ? 'openai' : dmBotId === 'claude-3' ? 'anthropic' : dmBotId === 'llama' ? 'together' : dmBotId as keyof typeof modelIds];
                // FIX: Pass currentChat.adviceMode instead of false
                const response = await sendMessageToLLM(dmBotId, [promptMessage], apiKey, modelId, userName || 'User', apiKeys.tavily, false, loreBookEnabled ? loreBook : undefined, false, useStore.getState().userBio, useStore.getState().webSearchEnabled, false, apiKeys.stability, useStore.getState().imageGenerationEnabled, true, true, currentChat.characterData, currentChat.mysteryMode, currentChat.codeMode);

                const botMessage: Message = {
                    id: crypto.randomUUID(),
                    role: 'assistant',
                    content: response.error ? `⚠️ ${response.error}` : response.content,
                    model: dmBotId,
                    timestamp: Date.now(),
                    imageUrl: response.imageUrl,
                    webSearchQuery: response.webSearchQuery,
                    usedStabilityAI: response.usedStabilityAI
                };

                addMessage(chatId, botMessage);

                // 4. Trigger other bots to introduce themselves (optional, maybe wait for user first?)
                // Let's wait for the user to respond first to keep it clean.

            } catch (error) {
                console.error("Error starting adventure:", error);
            } finally {
                setEvaluatingBot(null);
                setTypingBots([]);
            }
        }
    };

    const handleToggleStoryMode = async () => {
        if (!currentChatId || !currentChat) return;

        toggleStoryMode(currentChatId);

        // If turning ON and chat is empty, generate a dynamic start
        if (!currentChat.storyMode && currentChat.messages.length === 0) {
            const enabledBots = currentChat.enabledBots;
            if (enabledBots.length === 0) {
                return;
            }

            // Pick a random bot to start
            const starterBot = enabledBots[Math.floor(Math.random() * enabledBots.length)];

            setEvaluatingBot(starterBot);
            setTypingBots([starterBot]);

            try {
                // Create a temporary system message to prompt the bot
                const promptMessage: Message = {
                    id: 'system-prompt',
                    role: 'user',
                    content: "Start a new collaborative story with a unique, creative opening paragraph. Set the scene, tone, and genre. Do not use a title. Just start writing.",
                    model: 'System',
                    timestamp: Date.now()
                };

                const apiKey = apiKeys[starterBot === 'gpt-4' ? 'openai' : starterBot === 'claude-3' ? 'anthropic' : starterBot === 'llama' ? 'together' : starterBot as keyof typeof apiKeys] || '';
                const modelId = modelIds[starterBot === 'gpt-4' ? 'openai' : starterBot === 'claude-3' ? 'anthropic' : starterBot === 'llama' ? 'together' : starterBot as keyof typeof modelIds];
                const should = await shouldBotRespond(starterBot, [promptMessage], apiKey, modelId, userName || 'User', false, useStore.getState().userBio, false, false);
                if (should) {
                    const response = await sendMessageToLLM(starterBot, [promptMessage], apiKey, modelId, userName || 'User', apiKeys.tavily, false, loreBookEnabled ? loreBook : undefined, true, useStore.getState().userBio, useStore.getState().webSearchEnabled, false, apiKeys.stability, useStore.getState().imageGenerationEnabled, false, false, undefined, false, false);

                    const botMessage: Message = {
                        id: crypto.randomUUID(),
                        role: 'assistant',
                        content: response.error ? `⚠️ ${response.error}` : response.content,
                        model: starterBot,
                        timestamp: Date.now(),
                        imageUrl: response.imageUrl,
                        webSearchQuery: response.webSearchQuery,
                        usedStabilityAI: response.usedStabilityAI
                    };

                    addMessage(currentChatId, botMessage);
                }
            } catch (error) {
                console.error("Error starting story:", error);
            } finally {
                setEvaluatingBot(null);
                setTypingBots([]);
            }
        }
    };

    if (!currentChatId || !currentChat) {
        return (
            <div className="flex-1 flex flex-col h-full bg-gray-50 dark:bg-gray-900">
                {/* Header for dragging */}
                <div className={cn(
                    "h-16 border-b border-gray-200 dark:border-gray-800 flex items-center justify-between px-4 bg-white/80 dark:bg-gray-900/80 backdrop-blur-sm drag-region transition-all",
                    !isSidebarOpen && "pl-24"
                )}>
                    <div className="flex items-center gap-3">
                        <button
                            onClick={toggleSidebar}
                            className="p-2 hover:bg-gray-200 dark:hover:bg-gray-800 rounded-lg transition-colors no-drag"
                        >
                            <PanelLeftOpen size={20} className="text-gray-600 dark:text-gray-400" />
                        </button>
                    </div>
                </div>

                {/* Empty state message */}
                <div className="flex-1 flex items-center justify-center p-8">
                    <div className="text-center max-w-md">
                        {/* Consortium Icon */}
                        <div className="mx-auto mb-6 w-24 h-24">
                            <img src="./consortium.svg" alt="Consortium" className="w-full h-full object-contain" />
                        </div>

                        {/* Title */}
                        <h2 className="text-2xl font-bold text-gray-900 dark:text-white mb-3">
                            Welcome to Consortium
                        </h2>

                        {/* Description */}
                        <p className="text-gray-600 dark:text-gray-400 mb-8">
                            Start a conversation with multiple AI models at once. They'll collaborate, debate, and help you explore ideas from different perspectives.
                        </p>

                        {/* Quick actions */}
                        <div className="space-y-3 mb-4">
                            <button
                                onClick={createChat}
                                className="w-full px-6 py-3 bg-blue-600 hover:bg-blue-700 text-white rounded-lg font-medium transition-colors flex items-center justify-center gap-2 shadow-md hover:shadow-lg mb-8"
                            >
                                <MessageSquare size={18} />
                                Start New Chat
                            </button>

                            {/* Feature highlights */}
                            <div className="mt-16 grid grid-cols-3 gap-4 text-sm">
                                <div className="flex items-start gap-2 text-left">
                                    <Sparkles size={16} className="text-blue-500 flex-shrink-0 mt-0.5" />
                                    <div>
                                        <div className="font-medium text-gray-900 dark:text-white">Multiple AIs</div>
                                        <div className="text-gray-600 dark:text-gray-400">Chat with 6 models</div>
                                    </div>
                                </div>
                                <div className="flex items-start gap-2 text-left">
                                    <Zap size={16} className="text-green-500 flex-shrink-0 mt-0.5" />
                                    <div>
                                        <div className="font-medium text-gray-900 dark:text-white">Auto Mode</div>
                                        <div className="text-gray-600 dark:text-gray-400">Continuous chat</div>
                                    </div>
                                </div>
                                <div className="flex items-start gap-2 text-left">
                                    <Star size={16} className="text-yellow-500 flex-shrink-0 mt-0.5" />
                                    <div>
                                        <div className="font-medium text-gray-900 dark:text-white">Story Mode</div>
                                        <div className="text-gray-600 dark:text-gray-400">Collaborative tales</div>
                                    </div>
                                </div>
                                <div className="flex items-start gap-2 text-left">
                                    <Sword size={16} className="text-purple-500 flex-shrink-0 mt-0.5" />
                                    <div>
                                        <div className="font-medium text-gray-900 dark:text-white">Adventure Mode</div>
                                        <div className="text-gray-600 dark:text-gray-400">RPG campaigns</div>
                                    </div>
                                </div>
                                <div className="flex items-start gap-2 text-left">
                                    <Scale size={16} className="text-blue-500 flex-shrink-0 mt-0.5" />
                                    <div>
                                        <div className="font-medium text-gray-900 dark:text-white">Debate Mode</div>
                                        <div className="text-gray-600 dark:text-gray-400">Explore all sides</div>
                                    </div>
                                </div>
                                <div className="flex items-start gap-2 text-left">
                                    <Flame size={16} className="text-orange-500 flex-shrink-0 mt-0.5" />
                                    <div>
                                        <div className="font-medium text-gray-900 dark:text-white">Chaos Mode</div>
                                        <div className="text-gray-600 dark:text-gray-400">Unpredictable fun</div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        );
    }

    return (
        <div className="flex flex-col h-full w-full overflow-hidden">
            {/* Header - Now spans full width of the interface */}
            <div className={cn(
                "h-16 border-b border-gray-200 dark:border-gray-800 flex items-center justify-between px-4 bg-white dark:bg-gray-900 z-10 drag-region transition-all",
                !isSidebarOpen && "pl-24"
            )}>
                <div className="flex items-center gap-3 min-w-0 flex-1">
                    <button
                        onClick={toggleSidebar}
                        className="p-2 hover:bg-gray-100 dark:hover:bg-gray-800 rounded-lg text-gray-500 dark:text-gray-400 transition-colors no-drag flex-shrink-0"
                    >
                        {isSidebarOpen ? <PanelLeftClose size={20} /> : <PanelLeftOpen size={20} />}
                    </button>
                    {!isSidebarOpen && (
                        <div className="flex flex-col min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                                <h2 className="font-semibold text-gray-900 dark:text-white truncate">
                                    {currentChat?.title || 'New Chat'}
                                </h2>
                                {currentChat?.autoMode && (
                                    <span className="text-xs px-2 py-0.5 bg-green-500/10 text-green-600 dark:text-green-400 rounded-full border border-green-500/20 flex items-center gap-1">
                                        <Zap size={10} className="fill-current" />
                                        Auto
                                    </span>
                                )}
                                {currentChat?.storyMode && (
                                    <span className="text-xs px-2 py-0.5 bg-yellow-500/10 text-yellow-600 dark:text-yellow-400 rounded-full border border-yellow-500/20 flex items-center gap-1">
                                        <Star size={10} />
                                        Story
                                    </span>
                                )}
                                {currentChat?.chaosMode && (
                                    <span className="text-xs px-2 py-0.5 bg-orange-500/10 text-orange-600 dark:text-orange-400 rounded-full border border-orange-500/20 flex items-center gap-1">
                                        <Flame size={10} className="fill-current" />
                                        Chaos
                                    </span>
                                )}
                                {currentChat?.adviceMode && (
                                    <span className="text-xs px-2 py-0.5 bg-red-500/10 text-red-600 dark:text-red-400 rounded-full border border-red-500/20 flex items-center gap-1">
                                        <Heart size={10} className="fill-current" />
                                        Advice
                                    </span>
                                )}
                                {currentChat?.adventureMode && (
                                    <span className="text-xs px-2 py-0.5 bg-purple-500/10 text-purple-600 dark:text-purple-400 rounded-full border border-purple-500/20 flex items-center gap-1">
                                        <Sword size={10} className="fill-current" />
                                        Adventure
                                    </span>
                                )}
                                {currentChat?.debateMode && (
                                    <span className="text-xs px-2 py-0.5 bg-blue-500/10 text-blue-600 dark:text-blue-400 rounded-full border border-blue-500/20 flex items-center gap-1">
                                        <Scale size={10} className="fill-current" />
                                        Debate
                                    </span>
                                )}
                            </div>
                            <div className="flex items-center gap-2 text-xs text-gray-500 dark:text-gray-400">
                                <span className="flex items-center gap-1">
                                    <Users size={12} />
                                    {currentChat?.enabledBots.filter(botId => availableBots.some(b => b.id === botId)).length || 0} bots active
                                </span>
                            </div>
                        </div>
                    )
                    }
                </div >

                <div className="flex items-center gap-2 flex-shrink-0">
                    <div className="flex items-center gap-2 no-drag flex-shrink-0">
                        {/* Control Buttons - Modes Dropdown */}
                        <div className="relative" ref={dropdownRef}>
                            <div className="flex items-center gap-1 bg-gray-100 dark:bg-gray-800/50 p-1 rounded-lg border border-gray-200 dark:border-gray-700/50">
                                <button
                                    onClick={() => setIsModesDropdownOpen(!isModesDropdownOpen)}
                                    className={cn(
                                        "flex items-center gap-2 px-3 py-2 rounded-md transition-all",
                                        (currentChat?.storyMode || currentChat?.debateMode || currentChat?.chaosMode || currentChat?.mysteryMode || currentChat?.adviceMode || currentChat?.adventureMode || currentChat?.codeMode)
                                            ? "bg-blue-500/20 text-blue-600 dark:text-blue-400 shadow-sm"
                                            : "text-gray-700 dark:text-gray-300 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                                    )}
                                >
                                    <Wand2 size={18} />
                                    <span className="text-sm font-medium">Modes</span>
                                    <ChevronDown size={14} className={cn("transition-transform", isModesDropdownOpen && "rotate-180")} />
                                </button>
                            </div>

                            <AnimatePresence>
                                {isModesDropdownOpen && (
                                    <motion.div
                                        initial={{ opacity: 0, y: 10, scale: 0.95 }}
                                        animate={{ opacity: 1, y: 0, scale: 1 }}
                                        exit={{ opacity: 0, y: 10, scale: 0.95 }}
                                        transition={{ duration: 0.15 }}
                                        className="absolute right-0 top-full mt-2 w-56 bg-white dark:bg-gray-900 border border-gray-200 dark:border-gray-800 rounded-xl shadow-xl z-50 overflow-hidden"
                                    >
                                        <div className="p-1.5 flex flex-col gap-0.5">
                                            {/* Story Mode */}
                                            <button
                                                onClick={() => { handleToggleStoryMode(); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.storyMode ? "bg-yellow-500/10 text-yellow-600 dark:text-yellow-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Star size={16} className={cn(currentChat?.storyMode && "fill-current")} />
                                                <span>Story Mode</span>
                                            </button>

                                            {/* Debate Mode */}
                                            <button
                                                onClick={() => { currentChatId && handleToggleDebateMode(currentChatId); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.debateMode ? "bg-blue-500/10 text-blue-600 dark:text-blue-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Scale size={16} className={cn(currentChat?.debateMode && "fill-current")} />
                                                <span>Debate Mode</span>
                                            </button>

                                            {/* Chaos Mode */}
                                            <button
                                                onClick={() => { toggleChaosMode(currentChatId!); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.chaosMode ? "bg-orange-500/10 text-orange-600 dark:text-orange-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Flame size={16} className={cn(currentChat?.chaosMode && "fill-current")} />
                                                <span>Chaos Mode</span>
                                            </button>

                                            {/* Mystery Mode */}
                                            <button
                                                onClick={() => { toggleMysteryMode(currentChatId!); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.mysteryMode ? "bg-teal-500/10 text-teal-600 dark:text-teal-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Search size={16} className={cn(currentChat?.mysteryMode && "stroke-[3px]")} />
                                                <span>Mystery Mode</span>
                                            </button>

                                            {/* Advice Mode */}
                                            <button
                                                onClick={() => { currentChatId && handleToggleAdviceMode(currentChatId); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.adviceMode ? "bg-red-500/10 text-red-600 dark:text-red-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Heart size={16} className={cn(currentChat?.adviceMode && "fill-current")} />
                                                <span>Advice Mode</span>
                                            </button>

                                            {/* Adventure Mode */}
                                            <button
                                                onClick={() => { currentChatId && handleToggleAdventureMode(currentChatId); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.adventureMode ? "bg-purple-500/10 text-purple-600 dark:text-purple-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Sword size={16} className={cn(currentChat?.adventureMode && "fill-current")} />
                                                <span>Adventure Mode</span>
                                            </button>

                                            {/* Code Mode */}
                                            <button
                                                onClick={() => { toggleCodeMode(currentChatId!); setIsModesDropdownOpen(false); }}
                                                className={cn(
                                                    "w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left text-sm transition-colors",
                                                    currentChat?.codeMode ? "bg-emerald-500/10 text-emerald-600 dark:text-emerald-400" : "text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-800"
                                                )}
                                            >
                                                <Code size={16} className={cn(currentChat?.codeMode && "stroke-[3px]")} />
                                                <span>Code Mode</span>
                                            </button>
                                        </div>
                                    </motion.div>
                                )}
                            </AnimatePresence>
                        </div>

                    </div>

                    {/* Tools Group */}
                    <div className="flex items-center gap-2 bg-gray-100 dark:bg-gray-800/50 rounded-lg p-1 border border-gray-200 dark:border-gray-700/50">
                        {/* Lore Book Toggle */}
                        <div className="flex items-center gap-1">
                            {loreBookEnabled && (
                                <button
                                    onClick={toggleLoreUpdates}
                                    className={cn(
                                        "p-2 rounded-md transition-all relative group",
                                        showLoreUpdates
                                            ? "bg-purple-500/20 text-purple-600 dark:text-purple-400 shadow-sm"
                                            : "text-gray-500 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                                    )}
                                >
                                    {showLoreUpdates ? <Eye size={18} /> : <EyeOff size={18} />}
                                    <span className="absolute top-full mt-2 left-1/2 -translate-x-1/2 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                        {showLoreUpdates ? "Hide Lore Updates" : "Show Lore Updates"}
                                    </span>
                                </button>
                            )}
                            <button
                                onClick={toggleLoreBook}
                                className={cn(
                                    "p-2 rounded-md transition-all relative group",
                                    loreBookEnabled
                                        ? "bg-purple-500/20 text-purple-600 dark:text-purple-400 shadow-sm"
                                        : "text-gray-500 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                                )}
                            >
                                {loreBookEnabled ? <BookOpen size={18} /> : <Book size={18} />}
                                <span className="absolute top-full mt-2 left-1/2 -translate-x-1/2 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                    {loreBookEnabled ? "Disable Lore Book" : "Enable Lore Book"}
                                </span>
                            </button>
                        </div>

                        <div className="w-px h-4 bg-gray-300 dark:bg-gray-600 mx-1" />

                        {/* Web Search Toggle */}
                        <button
                            onClick={toggleWebSearch}
                            className={cn(
                                "p-2 rounded-md transition-all relative group",
                                webSearchEnabled
                                    ? "bg-blue-500/20 text-blue-600 dark:text-blue-400 shadow-sm"
                                    : "text-gray-500 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                            )}
                        >
                            <Globe size={18} />
                            <span className="absolute top-full mt-2 left-1/2 -translate-x-1/2 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                {webSearchEnabled ? "Disable Web Search" : "Enable Web Search"}
                            </span>
                        </button>

                        <div className="w-px h-4 bg-gray-300 dark:bg-gray-600 mx-1" />

                        {/* Image Generation Toggle */}
                        <button
                            onClick={toggleImageGeneration}
                            className={cn(
                                "p-2 rounded-md transition-all relative group",
                                imageGenerationEnabled
                                    ? "bg-pink-500/20 text-pink-600 dark:text-pink-400 shadow-sm"
                                    : "text-gray-500 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                            )}
                        >
                            <ImageIcon size={18} />
                            <span className="absolute top-full mt-2 left-1/2 -translate-x-1/2 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                {imageGenerationEnabled ? "Disable Image Generation" : "Enable Image Generation"}
                            </span>
                        </button>
                    </div>

                    {/* Auto Mode Toggle */}
                    <div className="flex items-center gap-1 bg-gray-100 dark:bg-gray-800/50 p-1 rounded-lg border border-gray-200 dark:border-gray-700/50">
                        <button
                            onClick={() => toggleAutoMode(currentChatId)}
                            className={cn(
                                "p-2 rounded-md transition-all relative group",
                                currentChat?.autoMode
                                    ? "bg-green-500/20 text-green-600 dark:text-green-400 shadow-sm"
                                    : "text-gray-500 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                            )}
                        >
                            <Zap size={18} className={cn(currentChat?.autoMode && "fill-current")} />
                            <span className="absolute top-full mt-2 left-1/2 -translate-x-1/2 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                {currentChat?.autoMode ? "Disable Auto Mode" : "Enable Auto Mode"}
                            </span>
                        </button>
                    </div>

                    {/* Control Buttons - Participants */}
                    <div className="flex items-center gap-1 bg-gray-100 dark:bg-gray-800/50 p-1 rounded-lg border border-gray-200 dark:border-gray-700/50">
                        <button
                            onClick={() => setShowParticipants(!showParticipants)}
                            className={cn(
                                "p-2 rounded-md transition-all relative group",
                                showParticipants
                                    ? "bg-blue-500/20 text-blue-600 dark:text-blue-400 shadow-sm"
                                    : "text-gray-500 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-700 hover:text-gray-900 dark:hover:text-gray-200"
                            )}
                        >
                            <div className="relative">
                                <Users size={18} />
                                {currentChat && currentChat.enabledBots.filter(botId => availableBots.some(b => b.id === botId)).length > 0 && (
                                    <span className="absolute -top-[14px] -right-[14px] bg-blue-600 text-white text-[9px] font-semibold rounded-full min-w-[16px] h-4 px-1 flex items-center justify-center">
                                        {currentChat.enabledBots.filter(botId => availableBots.some(b => b.id === botId)).length}
                                    </span>
                                )}
                            </div>
                            <span className="absolute top-full mt-2 right-0 px-2 py-1 bg-gray-100 dark:bg-gray-950 text-xs text-gray-900 dark:text-white rounded opacity-0 group-hover:opacity-100 transition-opacity whitespace-nowrap pointer-events-none border border-gray-700 dark:border-gray-600 z-20 shadow-lg">
                                Manage Participants
                            </span>
                        </button>
                    </div>
                </div>
            </div>

            <div className="flex-1 flex overflow-hidden">
                <div
                    className={cn(
                        "flex flex-col h-full bg-white dark:bg-gray-900 transition-none relative shrink-0",
                        !currentChat?.codeMode && "flex-1 w-full"
                    )}
                    style={currentChat?.codeMode ? { width: `${100 - codeCanvasWidth}%` } : {}}
                >
                    {/* Participants Panel */}
                    <AnimatePresence>
                        {
                            showParticipants && (
                                <motion.div
                                    initial={{ height: 0, opacity: 0 }}
                                    animate={{ height: 'auto', opacity: 1 }}
                                    exit={{ height: 0, opacity: 0 }}
                                    className="border-b border-gray-200 dark:border-gray-800 bg-gray-50/50 dark:bg-gray-900/50 backdrop-blur-sm overflow-hidden"
                                >
                                    <div className="p-4 flex flex-wrap gap-2 justify-center">
                                        {availableBots.map((bot) => {
                                            const isEnabled = currentChat?.enabledBots.includes(bot.id);
                                            return (
                                                <button
                                                    key={bot.id}
                                                    onClick={() => toggleBotInChat(currentChatId!, bot.id)}
                                                    className={cn(
                                                        "flex items-center gap-2 px-3 py-2 rounded-lg border transition-all duration-200",
                                                        isEnabled
                                                            ? "bg-blue-500/10 border-blue-500/50 text-blue-700 dark:text-blue-300 shadow-sm"
                                                            : "bg-white dark:bg-gray-800 border-gray-200 dark:border-gray-700 text-gray-500 dark:text-gray-400 hover:border-gray-300 dark:hover:border-gray-600 hover:bg-gray-50 dark:hover:bg-gray-700"
                                                    )}
                                                >
                                                    <div className="w-5 h-5 rounded-full overflow-hidden bg-gray-700 dark:bg-gray-700 p-0.5">
                                                        <img src={bot.icon} alt={bot.displayName} className="w-full h-full object-cover" />
                                                    </div>
                                                    <span className="text-sm font-medium">{bot.displayName}</span>
                                                    {isEnabled && <div className="w-1.5 h-1.5 rounded-full bg-blue-500 ml-1" />}
                                                </button>
                                            );
                                        })}
                                    </div>
                                </motion.div>
                            )
                        }
                    </AnimatePresence >

                    {/* Auto Mode Banner */}
                    {
                        currentChat.autoMode && (
                            <div className="bg-green-100 dark:bg-green-900/30 border-b border-green-200 dark:border-green-800 px-4 py-1 flex items-center justify-center gap-2 text-xs text-green-800 dark:text-green-200">
                                <Zap size={12} className="fill-current" />
                                <span className="font-bold">AUTO MODE ACTIVE:</span>
                                <span>Bots will reply automatically to each other.</span>
                                <Zap size={12} className="fill-current" />
                            </div>
                        )
                    }

                    {/* Story Mode Banner */}
                    {
                        currentChat.storyMode && (
                            <div className="bg-yellow-100 dark:bg-yellow-900/30 border-b border-yellow-200 dark:border-yellow-800 px-4 py-1 flex items-center justify-center gap-2 text-xs text-yellow-800 dark:text-yellow-200">
                                <Star size={12} className="fill-current" />
                                <span className="font-bold">STORY MODE ACTIVE:</span>
                                <span>Bots will focus on narrative and roleplay.</span>
                                <Star size={12} className="fill-current" />
                            </div>
                        )
                    }

                    {/* Advice Mode Banner */}
                    {
                        currentChat.adviceMode && (
                            <div className="bg-red-100 dark:bg-red-900/30 border-b border-red-200 dark:border-red-800 px-4 py-1 flex items-center justify-center gap-2 text-xs text-red-800 dark:text-red-200">
                                <Heart size={12} className="fill-current" />
                                <span className="font-bold">ADVICE MODE ACTIVE:</span>
                                <span>These bots are AI, not real therapists. For entertainment only.</span>
                                <Heart size={12} className="fill-current" />
                            </div>
                        )
                    }

                    {/* Debate Mode Banner */}
                    {
                        currentChat.debateMode && (
                            <div className="bg-blue-100 dark:bg-blue-900/30 border-b border-blue-200 dark:border-blue-800 px-4 py-1 flex items-center justify-center gap-2 text-xs text-blue-800 dark:text-blue-200">
                                <Scale size={12} className="fill-current" />
                                <span className="font-bold">DEBATE MODE ACTIVE:</span>
                                <span>Bots will debate the topic. Spectators will vote at the end.</span>
                                <Scale size={12} className="fill-current" />
                            </div>
                        )
                    }

                    {/* Adventure Mode Banner */}
                    {
                        currentChat.adventureMode && (
                            <div className="bg-purple-100 dark:bg-purple-900/30 border-b border-purple-200 dark:border-purple-800 px-4 py-1 flex items-center justify-between gap-2 text-xs text-purple-800 dark:text-purple-200">
                                <div className="flex items-center gap-2">
                                    <Sword size={12} className="fill-current" />
                                    <span className="font-bold">ADVENTURE MODE ACTIVE:</span>
                                    <span className="hidden sm:inline">The Dungeon Master is guiding the story. Roll for initiative!</span>
                                </div>
                                <div className="flex items-center gap-2">
                                    <button
                                        onClick={() => setShowCharacterSheet(true)}
                                        className="flex items-center gap-1 px-2 py-0.5 bg-purple-200 dark:bg-purple-800 rounded hover:bg-purple-300 dark:hover:bg-purple-700 transition-colors"
                                    >
                                        <User size={12} />
                                        Character Sheet
                                    </button>
                                    <button
                                        onClick={() => setShowDiceRoller(true)}
                                        className="flex items-center gap-1 px-2 py-0.5 bg-purple-200 dark:bg-purple-800 rounded hover:bg-purple-300 dark:hover:bg-purple-700 transition-colors"
                                    >
                                        <Dices size={12} />
                                        Dice Roller
                                    </button>
                                </div>
                            </div>
                        )
                    }

                    {/* Debate Setup Panel */}
                    {
                        currentChat.debateMode && currentChat.debateState && currentChat.debateState.round === 0 && (
                            <div className="p-4 bg-blue-50 dark:bg-blue-900/10 border-b border-blue-100 dark:border-blue-800">
                                <div className="max-w-2xl mx-auto space-y-4">
                                    <h3 className="text-lg font-semibold text-blue-900 dark:text-blue-100 flex items-center gap-2">
                                        <Scale size={20} />
                                        Setup Debate
                                    </h3>

                                    <div>
                                        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">Debate Topic</label>
                                        <input
                                            type="text"
                                            value={currentChat.debateState.topic}
                                            onChange={(e) => updateDebateState(currentChat.id, { topic: e.target.value })}
                                            placeholder="e.g., Playstation vs Xbox"
                                            className="w-full p-2 rounded border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-indigo-500"
                                        />
                                    </div>

                                    <div className="grid grid-cols-2 gap-4">
                                        <div>
                                            <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">Proponent (For)</label>
                                            <select
                                                value={currentChat.debateState.botId1 || ''}
                                                onChange={(e) => updateDebateState(currentChat.id, { botId1: e.target.value })}
                                                className="w-full p-2 rounded border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-indigo-500 mb-2"
                                            >
                                                <option value="">Select Bot</option>
                                                {availableBots.filter(b => currentChat.enabledBots.includes(b.id)).map(bot => (
                                                    <option key={bot.id} value={bot.id} disabled={bot.id === currentChat.debateState?.botId2}>
                                                        {bot.displayName}
                                                    </option>
                                                ))}
                                            </select>
                                            <input
                                                type="text"
                                                value={currentChat.debateState.bot1Position || ''}
                                                onChange={(e) => updateDebateState(currentChat.id, { bot1Position: e.target.value })}
                                                placeholder="Position (e.g. Playstation)"
                                                className="w-full p-2 rounded border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-indigo-500 text-sm"
                                            />
                                        </div>
                                        <div>
                                            <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">Opponent (Against)</label>
                                            <select
                                                value={currentChat.debateState.botId2 || ''}
                                                onChange={(e) => updateDebateState(currentChat.id, { botId2: e.target.value })}
                                                className="w-full p-2 rounded border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-indigo-500 mb-2"
                                            >
                                                <option value="">Select Bot</option>
                                                {availableBots.filter(b => currentChat.enabledBots.includes(b.id)).map(bot => (
                                                    <option key={bot.id} value={bot.id} disabled={bot.id === currentChat.debateState?.botId1}>
                                                        {bot.displayName}
                                                    </option>
                                                ))}
                                            </select>
                                            <input
                                                type="text"
                                                value={currentChat.debateState.bot2Position || ''}
                                                onChange={(e) => updateDebateState(currentChat.id, { bot2Position: e.target.value })}
                                                placeholder="Position (e.g. Xbox)"
                                                className="w-full p-2 rounded border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-indigo-500 text-sm"
                                            />
                                        </div>
                                    </div>

                                    <button
                                        disabled={!currentChat.debateState.topic || !currentChat.debateState.botId1 || !currentChat.debateState.botId2 || !currentChat.debateState.bot1Position || !currentChat.debateState.bot2Position}
                                        onClick={async () => {
                                            const botId1 = currentChat.debateState!.botId1!;
                                            const botId2 = currentChat.debateState!.botId2!;
                                            const topic = currentChat.debateState!.topic;
                                            const pos1 = currentChat.debateState!.bot1Position;
                                            const pos2 = currentChat.debateState!.bot2Position;

                                            updateDebateState(currentChat.id, { round: 1, currentTurn: botId1 });

                                            // Trigger opening statement
                                            const systemMessage: Message = {
                                                id: crypto.randomUUID(),
                                                role: 'user',
                                                content: `SYSTEM: DEBATE STARTED. Topic: "${topic}".\n\n${availableBots.find(b => b.id === botId1)?.displayName}, you are arguing FOR: "${pos1}".\n${availableBots.find(b => b.id === botId2)?.displayName}, you are arguing FOR: "${pos2}".\n\n${availableBots.find(b => b.id === botId1)?.displayName}, please make your opening statement supporting "${pos1}". Keep it concise and persuasive.`,
                                                timestamp: Date.now(),
                                                model: 'system',
                                                isLoreUpdate: false
                                            };
                                            addMessage(currentChat.id, systemMessage);

                                            const bot1ApiKey = apiKeys[botId1 === 'gpt-4' ? 'openai' : botId1 === 'claude-3' ? 'anthropic' : botId1 === 'llama' ? 'together' : botId1 as keyof typeof apiKeys] || '';
                                            const bot1ModelId = modelIds[botId1 === 'gpt-4' ? 'openai' : botId1 === 'claude-3' ? 'anthropic' : botId1 === 'llama' ? 'together' : botId1 as keyof typeof modelIds];

                                            setTimeout(() => {
                                                sendMessageToLLM(
                                                    botId1,
                                                    [...currentChat.messages, systemMessage],
                                                    bot1ApiKey,
                                                    bot1ModelId,
                                                    userName || 'User',
                                                    apiKeys.tavily,
                                                    false, // chaos
                                                    loreBookEnabled ? loreBook : undefined,
                                                    false, // story
                                                    useStore.getState().userBio,
                                                    useStore.getState().webSearchEnabled,
                                                    false, // advice
                                                    apiKeys.stability,
                                                    useStore.getState().imageGenerationEnabled,
                                                    currentChat.adventureMode, false, currentChat.characterData,
                                                    currentChat.mysteryMode,
                                                    currentChat.codeMode
                                                ).then(response => {
                                                    if (response) {
                                                        const botMessage: Message = {
                                                            id: crypto.randomUUID(),
                                                            role: 'assistant',
                                                            content: response.content,
                                                            model: botId1,
                                                            timestamp: Date.now(),
                                                            imageUrl: response.imageUrl,
                                                            webSearchQuery: response.webSearchQuery,
                                                            usedStabilityAI: response.usedStabilityAI
                                                        };
                                                        addMessage(currentChat.id, botMessage);
                                                        // updateDebateState(currentChat.id, { currentTurn: botId2 }); // Removed to let useEffect handle the turn change
                                                    }
                                                });
                                            }, 500);
                                        }}
                                        className="w-full py-2 bg-blue-600 hover:bg-blue-700 text-white rounded font-medium disabled:opacity-50 disabled:cursor-not-allowed transition-colors"
                                    >
                                        Start Debate
                                    </button>
                                </div>
                            </div>
                        )
                    }

                    {/* Chaos Mode Banner */}
                    {
                        currentChat.chaosMode && (
                            <div className="bg-orange-100 dark:bg-orange-900/30 border-b border-orange-200 dark:border-orange-800 px-4 py-1 flex items-center justify-center gap-2 text-xs text-orange-800 dark:text-orange-200">
                                <Flame size={12} className="fill-current animate-pulse" />
                                <span className="font-bold">CHAOS MODE ACTIVE:</span>
                                <span>Bots are angry and unpredictable.</span>
                                <Flame size={12} className="fill-current animate-pulse" />
                            </div>
                        )
                    }

                    {/* Mystery Mode Banner */}
                    {
                        currentChat.mysteryMode && (
                            <div className="bg-teal-100 dark:bg-teal-900/30 border-b border-teal-200 dark:border-teal-800 px-4 py-1 flex items-center justify-center gap-2 text-xs text-teal-800 dark:text-teal-200">
                                <Search size={12} className="stroke-[3px]" />
                                <span className="font-bold">MYSTERY MODE ACTIVE:</span>
                                <span>Solve the mystery with the bots.</span>
                                <Search size={12} className="stroke-[3px]" />
                            </div>
                        )
                    }

                    {/* Notification Toast */}
                    <AnimatePresence>
                        {notification && (
                            <motion.div
                                initial={{ opacity: 0, y: -20 }}
                                animate={{ opacity: 1, y: 0 }}
                                exit={{ opacity: 0, y: -20 }}
                                className="fixed top-20 left-1/2 -translate-x-1/2 z-50"
                            >
                                <div className="bg-blue-600/90 backdrop-blur text-white px-4 py-2 rounded-full shadow-lg border border-blue-500/50 flex items-center gap-2 text-sm font-medium">
                                    <Sparkles size={16} className="text-yellow-300" />
                                    {notification.message}
                                </div>
                            </motion.div>
                        )}
                    </AnimatePresence>

                    {/* Messages Area */}
                    {/* Messages Area */}
                    <div
                        ref={scrollContainerRef}
                        onScroll={handleScroll}
                        className="flex-1 overflow-y-auto p-4 space-y-6 scroll-smooth"
                    >
                        {currentChat?.messages
                            .filter(message => showLoreUpdates || !message.isLoreUpdate)
                            .map((message) => (
                                <ChatMessageComponent
                                    key={message.id}
                                    message={message}
                                    userName={userName || 'User'}
                                    isEditing={editingMessageId === message.id}
                                    editContent={editContent}
                                    setEditContent={setEditContent}
                                    handleCancelEdit={handleCancelEdit}
                                    handleSaveEdit={() => handleSaveEdit()}
                                    handleStartEdit={handleStartEdit}
                                    setViewingImage={setViewingImage}
                                    showNotification={showNotification}
                                />
                            ))}

                        {/* Typing Indicator */}
                        {(typingBots.length > 0 || evaluatingBot) && (
                            <div className="px-4 py-2 flex items-center gap-2 text-sm text-gray-500 dark:text-gray-400">
                                <div className="flex gap-1">
                                    <div className="w-2 h-2 bg-blue-500 rounded-full animate-bounce" style={{ animationDelay: '0ms' }} />
                                    <div className="w-2 h-2 bg-blue-500 rounded-full animate-bounce" style={{ animationDelay: '150ms' }} />
                                    <div className="w-2 h-2 bg-blue-500 rounded-full animate-bounce" style={{ animationDelay: '300ms' }} />
                                </div>
                                <span className="text-blue-500 dark:text-blue-400">
                                    {typingBots.length > 0
                                        ? `${typingBots.map(id => getBotDisplayName(id)).join(', ')} typing...`
                                        : `${getBotDisplayName(evaluatingBot!)} thinking...`
                                    }
                                </span>
                            </div>
                        )}

                        <div ref={messagesEndRef} />
                    </div>

                    {/* Input Area */}
                    <div className="pt-4 px-1.5 pb-1.5 bg-white dark:bg-gray-900 border-t border-gray-200 dark:border-gray-800">
                        <div className="w-full relative">
                            {/* Scroll to bottom button */}
                            {!isAtBottom && (
                                <button
                                    onClick={scrollToBottom}
                                    className="absolute -top-12 left-1/2 -translate-x-1/2 bg-white dark:bg-gray-800 text-blue-600 dark:text-blue-400 px-4 py-2 rounded-full shadow-lg border border-gray-200 dark:border-gray-700 text-sm font-medium hover:bg-gray-50 dark:hover:bg-gray-700 transition-colors z-20 flex items-center gap-2"
                                >
                                    <Scroll size={14} />
                                    Scroll to bottom
                                </button>
                            )}

                            <div className={cn(
                                "relative rounded-xl border transition-all duration-200 shadow-sm flex items-center gap-1.5 px-1.5 py-1",
                                "bg-gray-50 dark:bg-gray-800 border-gray-200 dark:border-gray-700 focus-within:ring-2 focus-within:ring-blue-500/50 focus-within:border-blue-500"
                            )}>
                                <div className="flex items-center gap-1">
                                    <button
                                        onClick={() => fileInputRef.current?.click()}
                                        className="h-8 w-8 flex items-center justify-center text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 hover:bg-gray-200 dark:hover:bg-gray-700 rounded-lg transition-colors"
                                        title="Upload Image"
                                    >
                                        <Paperclip size={18} />
                                    </button>
                                    <input
                                        type="file"
                                        ref={fileInputRef}
                                        onChange={handleImageSelect}
                                        accept="image/*"
                                        className="hidden"
                                    />
                                </div>

                                <div className="flex-1 min-w-0">
                                    {selectedImage && (
                                        <div className="pb-2">
                                            <div className="relative inline-block">
                                                <img src={selectedImage} alt="Selected" className="h-20 w-auto rounded-lg border border-gray-200 dark:border-gray-700" />
                                                <button
                                                    onClick={() => setSelectedImage(null)}
                                                    className="absolute -top-2 -right-2 bg-red-500 text-white rounded-full p-1 hover:bg-red-600 shadow-md"
                                                >
                                                    <X size={12} />
                                                </button>
                                            </div>
                                        </div>
                                    )}
                                    <textarea
                                        value={input}
                                        onChange={(e) => setInput(e.target.value)}
                                        onKeyDown={(e) => {
                                            if (e.key === 'Enter' && !e.shiftKey) {
                                                e.preventDefault();
                                                handleSend();
                                            }
                                        }}
                                        onPaste={(e) => {
                                            const items = e.clipboardData.items;
                                            for (let i = 0; i < items.length; i++) {
                                                if (items[i].type.indexOf('image') !== -1) {
                                                    e.preventDefault();
                                                    const blob = items[i].getAsFile();
                                                    if (blob) {
                                                        const reader = new FileReader();
                                                        reader.onload = (e) => {
                                                            if (e.target?.result) {
                                                                setSelectedImage(e.target.result as string);
                                                            }
                                                        };
                                                        reader.readAsDataURL(blob);
                                                    }
                                                    break;
                                                }
                                            }
                                        }}
                                        placeholder="Type a message..."
                                        className="w-full bg-transparent text-gray-900 dark:text-white py-0.5 max-h-32 min-h-[28px] resize-none focus:outline-none placeholder:text-gray-400 dark:placeholder:text-gray-500 leading-6"
                                        rows={1}
                                    />
                                </div>

                                <div className="flex items-center gap-2">
                                    <div className="text-xs text-gray-400 dark:text-gray-500 hidden sm:block whitespace-nowrap mb-2">
                                        {input.length > 0 ? `${input.length} chars` : ''}
                                    </div>
                                    <button
                                        onClick={handleSend}
                                        disabled={(!input.trim() && !selectedImage) || isProcessing}
                                        className={cn(
                                            (input.trim() || selectedImage) && !isProcessing
                                                ? "bg-blue-600 hover:bg-blue-500 text-white shadow-md hover:shadow-lg transform hover:-translate-y-0.5"
                                                : "bg-gray-200 dark:bg-gray-700 text-gray-400 dark:text-gray-500 cursor-not-allowed",
                                            "h-8 w-8 flex items-center justify-center rounded-lg transition-all duration-200"
                                        )}
                                    >
                                        {isProcessing ? (
                                            <div className="w-5 h-5 border-2 border-white/30 border-t-white rounded-full animate-spin" />
                                        ) : (
                                            <Send size={18} className={cn((input.trim() || selectedImage) && "fill-current")} />
                                        )}
                                    </button>
                                </div>
                            </div>
                        </div>
                        <div className="text-center mt-2">
                            <p className="text-xs text-gray-400 dark:text-gray-600">
                                AI can make mistakes. Please verify important information.
                            </p>
                        </div>
                    </div>
                    {/* Image Lightbox */}
                    <AnimatePresence>
                        {viewingImage && (
                            <motion.div
                                initial={{ opacity: 0 }}
                                animate={{ opacity: 1 }}
                                exit={{ opacity: 0 }}
                                onClick={() => setViewingImage(null)}
                                className="fixed inset-0 z-[100] bg-black/90 backdrop-blur-sm flex items-center justify-center p-4 cursor-zoom-out"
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

                    {/* Modals */}
                    <AnimatePresence>
                        {showDiceRoller && (
                            <Suspense fallback={null}>
                                <DiceRoller
                                    onRoll={(result) => {
                                        if (currentChatId) {
                                            addMessage(currentChatId, {
                                                id: crypto.randomUUID(),
                                                role: 'user',
                                                content: result,
                                                model: 'Dice',
                                                timestamp: Date.now()
                                            });
                                        }
                                    }}
                                    onClose={() => setShowDiceRoller(false)}
                                />
                            </Suspense>
                        )}
                        {showCharacterSheet && currentChatId && (
                            <Suspense fallback={null}>
                                <CharacterSheet
                                    chatId={currentChatId}
                                    onClose={() => setShowCharacterSheet(false)}
                                />
                            </Suspense>
                        )}
                    </AnimatePresence>
                </div> {/* Closes chat flex container */}

                {currentChat?.codeMode && currentChatId && (
                    <>
                        <div
                            onMouseDown={handleMouseDown}
                            className="w-1.5 hover:w-2 z-50 bg-gray-200 dark:bg-gray-800 hover:bg-blue-500/50 dark:hover:bg-blue-500/50 cursor-col-resize hidden sm:block h-full transition-colors shrink-0"
                            title="Drag to resize"
                        />
                        <div
                            className="h-full bg-[#1e1e1e] flex flex-col overflow-hidden shrink-0 border-l border-gray-200 dark:border-gray-800 transition-none"
                            style={{ width: `calc(${codeCanvasWidth}% - 6px)` }}
                        >
                            <Suspense fallback={
                                <div className="flex items-center justify-center h-full text-gray-400 font-mono text-sm">
                                    Initializing workspace...
                                </div>
                            }>
                                <CodeCanvas
                                    chatId={currentChatId}
                                    files={currentChat?.codeFiles || []}
                                    onClose={() => toggleCodeMode(currentChatId)}
                                />
                            </Suspense>
                        </div>
                    </>
                )}
            </div>
        </div>
    );
};
