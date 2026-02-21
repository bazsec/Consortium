
import { Message, LoreEntry, Chat } from '../../store/useStore';
import { LLMResponse } from '../llm';
import { getSystemPrompt } from '../systemPrompts';
import { urlToBase64 } from '../llmUtils';

export async function callGemini(messages: Message[], apiKey: string, modelId: string = 'gemini-pro', userName: string, _imageUrl?: string, isChaosMode?: boolean, loreEntries?: LoreEntry[], isStoryMode?: boolean, userBio?: string, webSearchEnabled?: boolean, isAdviceMode?: boolean, stabilityApiKey?: string, imageGenerationEnabled?: boolean, isAdventureMode?: boolean, isDM?: boolean, characterData?: Chat['characterData'], isMysteryMode?: boolean, isCodeMode?: boolean): Promise<LLMResponse> {
    try {
        const systemPrompt = getSystemPrompt(userName, 'gemini', isChaosMode, loreEntries, isStoryMode, userBio, webSearchEnabled, isAdviceMode, stabilityApiKey, imageGenerationEnabled, isAdventureMode, isDM, characterData, isMysteryMode, isCodeMode);

        const geminiContents: any[] = [];

        for (const m of messages) {
            const role = m.role === 'user' ? 'user' : (m.model === 'gemini' ? 'model' : 'user');
            let content = m.content;

            if (role === 'user' && m.role !== 'user') {
                content = `[${m.model}]: ${content}`;
            } else if (role === 'user' && m.role === 'user') {
                content = `[${userName}]: ${content}`;
            }

            const parts: any[] = [{ text: content }];

            if (m.imageUrl) {
                const base64Image = await urlToBase64(m.imageUrl);
                if (base64Image) {
                    parts.push({
                        inlineData: {
                            mimeType: base64Image.mimeType,
                            data: base64Image.data
                        }
                    });
                }
            }

            geminiContents.push({ role, parts });
        }

        // Prepend system prompt
        if (geminiContents.length > 0 && geminiContents[0].role === 'user') {
            geminiContents[0].parts[0].text = `${systemPrompt}\n\n${geminiContents[0].parts[0].text}`;
        } else {
            geminiContents.unshift({ role: 'user', parts: [{ text: systemPrompt }] });
        }

        const response = await fetch(`https://generativelanguage.googleapis.com/v1beta/models/${modelId}:generateContent?key=${apiKey}`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ contents: geminiContents })
        });

        const data = await response.json();

        if (!response.ok) {
            return { content: '', error: data.error?.message || 'Failed to fetch from Gemini' };
        }

        if (data.candidates && data.candidates.length > 0 && data.candidates[0].content && data.candidates[0].content.parts.length > 0) {
            let textContent = '';
            let imageUrl = undefined;

            for (const part of data.candidates[0].content.parts) {
                if (part.text) {
                    textContent += part.text;
                }
                if (part.inlineData && part.inlineData.mimeType.startsWith('image/')) {
                    imageUrl = `data:${part.inlineData.mimeType};base64,${part.inlineData.data}`;
                }
            }

            return { content: textContent, imageUrl: imageUrl };
        } else {
            return { content: '', error: 'Empty response from Gemini' };
        }

    } catch (error) {
        return { content: '', error: error instanceof Error ? error.message : 'Unknown error' };
    }
}
