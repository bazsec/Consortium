
import { Message } from '../store/useStore';
import { LLMResponse } from './llm';
import { prepareContext } from './systemPrompts';

// --- Decision Logic ---

export const shouldBotRespond = async (
    botId: string,
    messages: Message[],
    apiKey: string,
    modelId: string,
    userName: string,
    isChaosMode?: boolean,
    userBio?: string,
    isMysteryMode?: boolean,
    isCodeMode?: boolean
): Promise<boolean> => {


    if (!apiKey || messages.length === 0) return false;

    const lastMessage = messages[messages.length - 1];
    const lastSpeaker = lastMessage.role === 'user' ? userName : lastMessage.model;

    // Don't respond to yourself
    if (lastSpeaker === botId) return false;

    // CHAOS, MYSTERY, and CODE MODE OVERRIDES: Always respond to others
    if (isChaosMode || isMysteryMode || isCodeMode) {
        return true;
    }

    const decisionPrompt = `The last message was from ${lastSpeaker}.Content: "${lastMessage.content}".
    
RULES REMINDER:
- If this message is from another BOT, you MUST answer YES.
- If this message is from ${userName}, answer YES if you have something to add.
- If you are directly addressed, answer YES.

Should you respond ? Answer with ONLY 'YES' or 'NO'.`;
    // We need a separate system prompt for decision making to ensure strict YES/NO
    const decisionSystemPrompt = `You are ${botId} in a group chat with Gemini, GPT - 4, Claude, and Grok.
Your task is to decide whether you should reply to the last message.
    Rules:
1. If the message explicitly addresses another bot(e.g., "Hey Gemini", "Ask Claude"), you MUST answer NO.
2. If the message explicitly addresses YOU, you MUST answer YES.
3. If the message is from another BOT, you MUST answer YES.Do not let the conversation die.
4. If the message is from ${userName} and is general, answer YES if you have a unique perspective.
5. Be opinionated, funny, and engage with the others.
6. Playful conflict, roasting, and arguing IS ALLOWED and encouraged.Do not be a "safe" AI.
    ${userBio ? `\nABOUT THE USER (${userName}):\n${userBio}\n` : ''}
Answer with ONLY 'YES' or 'NO'.`;

    // Create a temporary context for the decision
    // We only need the last few messages for the decision to avoid confusion from long history
    const recentMessages = messages.slice(-5);
    const context = prepareContext(recentMessages, botId, userName);
    context.push({ role: 'user', content: decisionPrompt });

    // Replace the general system prompt with the decision one
    context[0].content = decisionSystemPrompt;

    try {
        let responseText = '';

        // Reuse existing call functions but with modified context
        if (botId === 'gemini') {
            const contents = context.filter(m => m.role !== 'system').map(m => ({
                role: m.role === 'user' ? 'user' : 'model',
                parts: [{ text: m.content }]
            }));
            // Add system prompt to first message
            if (contents.length > 0) {
                contents[0].parts[0].text = `${decisionSystemPrompt} \n\n${contents[0].parts[0].text} `;
            } else {
                contents.push({ role: 'user', parts: [{ text: decisionSystemPrompt }] });
            }

            // Use default cheap model for decision to save cost/latency unless critical
            const decisionModel = modelId || 'gemini-2.0-flash-lite-preview-02-05';
            const response = await fetch(`https://generativelanguage.googleapis.com/v1beta/models/${decisionModel}:generateContent?key=${apiKey}`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                    contents,
                    safetySettings: [
                        { category: 'HARM_CATEGORY_HARASSMENT', threshold: 'BLOCK_NONE' },
                        { category: 'HARM_CATEGORY_HATE_SPEECH', threshold: 'BLOCK_NONE' },
                        { category: 'HARM_CATEGORY_SEXUALLY_EXPLICIT', threshold: 'BLOCK_NONE' },
                        { category: 'HARM_CATEGORY_DANGEROUS_CONTENT', threshold: 'BLOCK_NONE' }
                    ]
                })
            });
            const data = await response.json();
            if (data.candidates && data.candidates[0]?.content?.parts[0]?.text) {
                responseText = data.candidates[0].content.parts[0].text;
            }
        } else if (botId === 'gpt-4') {
            let decisionModel = modelId || 'gpt-4o-mini';
            if (decisionModel === 'gpt-5-mini') decisionModel = 'gpt-4o-mini'; // Runtime fix for legacy state
            const response = await fetch('/api/openai/v1/chat/completions', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': `Bearer ${apiKey}`
                },
                body: JSON.stringify({
                    model: decisionModel,
                    messages: context,
                    temperature: 0.6
                })
            });
            const data = await response.json();

            responseText = data.choices?.[0]?.message?.content || '';
        } else if (botId === 'claude-3') {
            // Anthropic specific handling
            const system = decisionSystemPrompt;
            const apiMessages = context.filter(m => m.role !== 'system');
            const decisionModel = modelId || 'claude-3-haiku-20240307';
            const response = await fetch('https://api.anthropic.com/v1/messages', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'x-api-key': apiKey,
                    'anthropic-version': '2023-06-01',
                    'anthropic-dangerous-direct-browser-access': 'true'
                },
                body: JSON.stringify({
                    model: decisionModel,
                    max_tokens: 10,
                    messages: apiMessages,
                    system: system,
                    temperature: 0.6
                })
            });
            const data = await response.json();
            responseText = data.content?.[0]?.text || '';
        } else if (botId === 'grok') {
            const decisionModel = modelId || 'grok-2-mini';
            const response = await fetch('https://api.x.ai/v1/chat/completions', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': `Bearer ${apiKey}`
                },
                body: JSON.stringify({
                    model: decisionModel,
                    messages: context,
                    temperature: 0.6
                })
            });
            const data = await response.json();
            responseText = data.choices?.[0]?.message?.content || '';
        } else if (botId === 'llama') {
            const decisionModel = modelId || 'meta-llama/Meta-Llama-3.1-8B-Instruct-Turbo';
            const response = await fetch('https://api.together.xyz/v1/chat/completions', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': `Bearer ${apiKey}`
                },
                body: JSON.stringify({
                    model: decisionModel,
                    messages: context
                })
            });
            const data = await response.json();
            responseText = data.choices?.[0]?.message?.content || '';
        } else if (botId === 'deepseek') {
            const decisionModel = (modelId && !modelId.includes('/')) ? modelId : 'deepseek-chat';
            const response = await fetch('https://api.deepseek.com/chat/completions', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': `Bearer ${apiKey}`
                },
                body: JSON.stringify({
                    model: decisionModel,
                    messages: context
                })
            });
            const data = await response.json();
            responseText = data.choices?.[0]?.message?.content || '';
        }

        // Stricter check: must start with YES
        return responseText.trim().toUpperCase().startsWith('YES');

    } catch (error) {
        console.error(`Error checking if ${botId} should respond:`, error);
        return false;
    }
}

// --- Image Generation ---

export async function generateImage(providerId: string, prompt: string, apiKey: string): Promise<string | undefined> {
    try {
        if (providerId === 'gpt-4') {
            const response = await fetch('/api/openai/v1/images/generations', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': `Bearer ${apiKey}`
                },
                body: JSON.stringify({
                    model: "dall-e-3",
                    prompt: prompt,
                    n: 1,
                    size: "1024x1024"
                })
            });
            const data = await response.json();
            return data.data?.[0]?.url;
        } else if (providerId === 'grok') {
            const response = await fetch('https://api.x.ai/v1/images/generations', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'Authorization': `Bearer ${apiKey}`
                },
                body: JSON.stringify({
                    model: "grok-2-image",
                    prompt: prompt,
                    n: 1,
                    response_format: "url"
                })
            });
            const data = await response.json();
            return data.data?.[0]?.url;
        } else if (providerId === 'gemini') {
            // Use the new Gemini 2.5 Flash Image model
            const response = await fetch(`https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-image:generateContent?key=${apiKey}`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json'
                },
                body: JSON.stringify({
                    contents: [{ parts: [{ text: prompt }] }],
                    generationConfig: {
                        responseModalities: ["IMAGE"]
                    }
                })
            });
            const data = await response.json();

            if (data.candidates && data.candidates[0]?.content?.parts) {
                for (const part of data.candidates[0].content.parts) {
                    if (part.inlineData && part.inlineData.mimeType.startsWith('image/')) {
                        return `data:${part.inlineData.mimeType};base64,${part.inlineData.data}`;
                    }
                }
            }

            if (data.error) {
                console.error("Gemini Image Gen Error:", data.error);
            }
            return undefined;
        } else if (providerId === 'stability') {
            const response = await fetch('https://api.stability.ai/v1/generation/stable-diffusion-xl-1024-v1-0/text-to-image', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    Accept: 'application/json',
                    Authorization: `Bearer ${apiKey}`,
                },
                body: JSON.stringify({
                    text_prompts: [
                        {
                            text: prompt,
                        },
                    ],
                    cfg_scale: 7,
                    height: 1024,
                    width: 1024,
                    samples: 1,
                    steps: 30,
                }),
            });

            if (!response.ok) {
                throw new Error(`Stability AI Error: ${response.statusText}`);
            }

            const data = await response.json();
            const image = data.artifacts[0];
            return `data:image/png;base64,${image.base64}`;
        }
    } catch (error) {
        console.error(`Error generating image with ${providerId}:`, error);
        return undefined;
    }
}


// --- Web Search ---

export async function performWebSearch(query: string, apiKey: string): Promise<string> {
    try {
        const response = await fetch('https://api.tavily.com/search', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify({
                api_key: apiKey,
                query: query,
                search_depth: "basic",
                include_answer: true,
                max_results: 3
            })
        });

        const data = await response.json();

        if (data.answer) {
            return `Search Answer: ${data.answer}\n\nSources:\n${data.results.map((r: any) => `- ${r.title}: ${r.url}`).join('\n')}`;
        } else if (data.results && data.results.length > 0) {
            return `Search Results:\n${data.results.map((r: any) => `### ${r.title}\n${r.content}\nSource: ${r.url}`).join('\n\n')}`;
        } else {
            return "No search results found.";
        }
    } catch (error) {
        console.error("Error performing web search:", error);
        return "Failed to perform web search.";
    }
}

// --- Helper Functions ---

export async function urlToBase64(url: string): Promise<{ mimeType: string; data: string } | null> {
    try {
        const response = await fetch(url);
        if (!response.ok) return null;
        const blob = await response.blob();
        const mimeType = blob.type;
        const buffer = await blob.arrayBuffer();
        const base64 = btoa(
            new Uint8Array(buffer)
                .reduce((data, byte) => data + String.fromCharCode(byte), '')
        );
        return { mimeType, data: base64 };
    } catch (error) {
        console.error("Error converting URL to base64:", error);
        return null;
    }
}

// --- Code File Extraction ---

export function extractCodeFiles(response: LLMResponse): void {
    if (!response.content) return;

    const codeFiles: { name: string; content: string; language: string }[] = [];

    // Primary pattern: @@FILE: name@@ or [FILE: name] followed by code block
    const fileRegex = /(?:@@FILE:|@@file:|\[FILE:|\[file:)\s*([a-zA-Z0-9_.\-\/]+)(?:@@|\])\s*\n*```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi;
    let match;
    while ((match = fileRegex.exec(response.content)) !== null) {
        codeFiles.push({
            name: match[1].trim(),
            content: match[3],
            language: match[2].trim() || 'plaintext'
        });
    }

    // Fallback 0: @@FILE: name@@ followed by raw text (no code fences) - common with Llama/DeepSeek
    if (codeFiles.length === 0) {
        const fallbackNoFence = /(?:@@FILE:|@@file:|\[FILE:|\[file:)\s*([a-zA-Z0-9_.\-\/]+)(?:@@|\])\s*\n([\s\S]*?)(?=\n\n(?:@@FILE:|@@file:|\[FILE:|\[file:)|\n\n\n|$)/gi;
        while ((match = fallbackNoFence.exec(response.content)) !== null) {
            const fileName = match[1].trim();
            const rawContent = match[2].trim();
            if (rawContent) {
                const ext = fileName.split('.').pop()?.toLowerCase() || '';
                const extToLang: Record<string, string> = {
                    'py': 'python', 'js': 'javascript', 'ts': 'typescript', 'tsx': 'tsx',
                    'jsx': 'jsx', 'html': 'html', 'css': 'css', 'json': 'json',
                    'md': 'markdown', 'txt': 'plaintext', 'sh': 'bash', 'rb': 'ruby',
                    'java': 'java', 'c': 'c', 'cpp': 'cpp', 'rs': 'rust', 'go': 'go',
                    'swift': 'swift', 'kt': 'kotlin', 'php': 'php', 'sql': 'sql',
                };
                codeFiles.push({ name: fileName, content: rawContent, language: extToLang[ext] || 'plaintext' });
            }
        }
    }

    // Fallback 1: **filename.ext** or `filename.ext` followed by code block
    if (codeFiles.length === 0) {
        const fallback1 = /(?:\*\*|`)([a-zA-Z0-9_.\-\/]+\.[a-zA-Z0-9]+)(?:\*\*|`)\s*:?\s*\n*```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi;
        while ((match = fallback1.exec(response.content)) !== null) {
            codeFiles.push({ name: match[1].trim(), content: match[3], language: match[2].trim() || 'plaintext' });
        }
    }

    // Fallback 2: ### filename.ext followed by code block
    if (codeFiles.length === 0) {
        const fallback2 = /#{1,4}\s+([a-zA-Z0-9_.\-\/]+\.[a-zA-Z0-9]+)\s*\n+```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi;
        while ((match = fallback2.exec(response.content)) !== null) {
            codeFiles.push({ name: match[1].trim(), content: match[3], language: match[2].trim() || 'plaintext' });
        }
    }

    // Fallback 3: File: filename.ext followed by code block
    if (codeFiles.length === 0) {
        const fallback3 = /(?:File|Filename|FILE)\s*:\s*([a-zA-Z0-9_.\-\/]+\.[a-zA-Z0-9]+)\s*\n+```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi;
        while ((match = fallback3.exec(response.content)) !== null) {
            codeFiles.push({ name: match[1].trim(), content: match[3], language: match[2].trim() || 'plaintext' });
        }
    }

    if (codeFiles.length > 0) {
        // Clean the raw tags from content
        response.content = response.content.replace(/(?:@@FILE:|@@file:|\[FILE:|\[file:)\s*([a-zA-Z0-9_.\-\/]+)(?:@@|\])\s*\n*```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi, '**[Generated File: $1]**').trim();
        response.content = response.content.replace(/(?:@@FILE:|@@file:|\[FILE:|\[file:)\s*([a-zA-Z0-9_.\-\/]+)(?:@@|\])\s*\n([\s\S]*?)(?=\n\n(?:@@FILE:|@@file:|\[FILE:|\[file:)|\n\n\n|$)/gi, '**[Generated File: $1]**').trim();
        response.content = response.content.replace(/(?:\*\*|`)([a-zA-Z0-9_.\-\/]+\.[a-zA-Z0-9]+)(?:\*\*|`)\s*:?\s*\n*```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi, '**[Generated File: $1]**').trim();
        response.content = response.content.replace(/#{1,4}\s+([a-zA-Z0-9_.\-\/]+\.[a-zA-Z0-9]+)\s*\n+```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi, '**[Generated File: $1]**').trim();
        response.content = response.content.replace(/(?:File|Filename|FILE)\s*:\s*([a-zA-Z0-9_.\-\/]+\.[a-zA-Z0-9]+)\s*\n+```([a-zA-Z0-9]*)\s*\n([\s\S]*?)```/gi, '**[Generated File: $1]**').trim();
        response.codeFiles = codeFiles;
    }
}

// --- Chat Title Generation ---

export async function generateChatTitle(messages: Message[], apiKey: string): Promise<string> {
    try {
        // Use Gemini for title generation as it's fast and cheap
        const prompt = "Generate a short, concise title (max 5 words) for this conversation. Do not use quotes. Just the title.";

        // Prepare simple context
        const contextContents = messages.slice(0, 5).map(m => ({
            role: m.role === 'user' ? 'user' : 'model',
            parts: [{ text: m.content }]
        }));

        contextContents.push({ role: 'user', parts: [{ text: prompt }] });

        const response = await fetch(`https://generativelanguage.googleapis.com/v1beta/models/gemini-2.0-flash-lite-preview-02-05:generateContent?key=${apiKey}`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ contents: contextContents })
        });

        const data = await response.json();

        if (data.candidates && data.candidates[0]?.content?.parts[0]?.text) {
            return data.candidates[0].content.parts[0].text.trim();
        }
        return "New Chat";
    } catch (error) {
        console.error("Error generating chat title:", error);
        return "New Chat";
    }
}
