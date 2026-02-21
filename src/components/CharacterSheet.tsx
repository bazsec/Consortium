import React, { useState, useEffect } from 'react';
import { User, Shield, Backpack, X, Save, Dices, Sparkles } from 'lucide-react';
import { motion } from 'framer-motion';
import { useStore } from '../store/useStore';

interface CharacterSheetProps {
    chatId: string;
    onClose: () => void;
}

export const CharacterSheet: React.FC<CharacterSheetProps> = ({ chatId, onClose }) => {
    const { chats, updateChat, setDefaultCharacterData } = useStore();
    const currentChat = chats.find(c => c.id === chatId);

    // Local state for form fields
    const [name, setName] = useState('');
    const [race, setRace] = useState('');
    const [charClass, setCharClass] = useState('');
    const [level, setLevel] = useState(1);
    const [stats, setStats] = useState({ str: 10, dex: 10, con: 10, int: 10, wis: 10, cha: 10 });
    const [inventory, setInventory] = useState('');
    const [spells, setSpells] = useState('');
    const [notes, setNotes] = useState('');

    // Load existing data if available
    useEffect(() => {
        if (currentChat?.characterData) {
            const data = currentChat.characterData;
            setName(data.name || '');
            setRace(data.race || '');
            setCharClass(data.class || '');
            setLevel(data.level || 1);
            setStats(data.stats || { str: 10, dex: 10, con: 10, int: 10, wis: 10, cha: 10 });
            setInventory(data.inventory || '');
            setSpells(data.spells || '');
            setNotes(data.notes || '');
        }
    }, [currentChat]);

    const handleSave = () => {
        if (!currentChat) return;

        const characterData = {
            name,
            race,
            class: charClass,
            level,
            stats,
            inventory,
            spells,
            notes
        };

        updateChat(chatId, { characterData });
        setDefaultCharacterData(characterData); // Save as default for future chats
        onClose();
    };

    const handleRollStats = () => {
        const newStats = {
            str: 0, dex: 0, con: 0, int: 0, wis: 0, cha: 0
        };

        // Roll 4d6 drop lowest for each stat
        (Object.keys(newStats) as Array<keyof typeof newStats>).forEach(stat => {
            const rolls = Array.from({ length: 4 }, () => Math.floor(Math.random() * 6) + 1);
            rolls.sort((a, b) => a - b);
            rolls.shift(); // Drop lowest
            newStats[stat] = rolls.reduce((a, b) => a + b, 0);
        });

        setStats(newStats);
    };

    return (
        <motion.div
            initial={{ opacity: 0, scale: 0.95 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.95 }}
            className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm p-4"
        >
            <div className="bg-white dark:bg-gray-900 w-full max-w-2xl rounded-2xl shadow-2xl border border-gray-200 dark:border-gray-700 overflow-hidden flex flex-col max-h-[90vh]">
                {/* Header */}
                <div className="p-4 border-b border-gray-200 dark:border-gray-800 flex items-center justify-between bg-gray-50 dark:bg-gray-800/50 flex-row-reverse">
                    <h2 className="text-xl font-bold text-gray-900 dark:text-white flex items-center gap-2">
                        <User className="text-purple-600 dark:text-purple-400" />
                        Character Sheet
                    </h2>
                    <button
                        onClick={onClose}
                        className="p-2 hover:bg-gray-200 dark:hover:bg-gray-700 rounded-full transition-colors"
                    >
                        <X size={20} className="text-gray-500 dark:text-gray-400" />
                    </button>
                </div>

                {/* Content */}
                <div className="flex-1 overflow-y-auto p-6 space-y-6">
                    {/* Basic Info */}
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                        <div className="space-y-2">
                            <label className="text-sm font-medium text-gray-700 dark:text-gray-300">Character Name</label>
                            <input
                                type="text"
                                value={name}
                                onChange={(e) => setName(e.target.value)}
                                className="w-full p-2 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500"
                                placeholder="e.g. Throg the Destroyer"
                            />
                        </div>
                        <div className="grid grid-cols-3 gap-2">
                            <div className="space-y-2">
                                <label className="text-sm font-medium text-gray-700 dark:text-gray-300">Race</label>
                                <input
                                    type="text"
                                    value={race}
                                    onChange={(e) => setRace(e.target.value)}
                                    className="w-full p-2 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500"
                                    placeholder="Human"
                                />
                            </div>
                            <div className="space-y-2">
                                <label className="text-sm font-medium text-gray-700 dark:text-gray-300">Class</label>
                                <input
                                    type="text"
                                    value={charClass}
                                    onChange={(e) => setCharClass(e.target.value)}
                                    className="w-full p-2 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500"
                                    placeholder="Fighter"
                                />
                            </div>
                            <div className="space-y-2">
                                <label className="text-sm font-medium text-gray-700 dark:text-gray-300">Level</label>
                                <input
                                    type="number"
                                    value={level}
                                    onChange={(e) => setLevel(parseInt(e.target.value) || 1)}
                                    className="w-full p-2 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500"
                                    min="1"
                                    max="20"
                                />
                            </div>
                        </div>
                    </div>

                    {/* Stats */}
                    <div>
                        <div className="flex items-center justify-between mb-3">
                            <h3 className="text-sm font-semibold text-gray-500 dark:text-gray-400 uppercase tracking-wider flex items-center gap-2">
                                <Shield size={14} />
                                Ability Scores
                            </h3>
                            <button
                                onClick={handleRollStats}
                                className="text-xs flex items-center gap-1 px-2 py-1 bg-purple-100 dark:bg-purple-900/30 text-purple-700 dark:text-purple-300 rounded hover:bg-purple-200 dark:hover:bg-purple-800 transition-colors"
                                title="Roll 4d6 drop lowest"
                            >
                                <Dices size={12} />
                                Roll Stats
                            </button>
                        </div>
                        <div className="grid grid-cols-3 md:grid-cols-6 gap-3">
                            {Object.entries(stats).map(([key, value]) => (
                                <div key={key} className="bg-gray-50 dark:bg-gray-800 p-3 rounded-lg text-center border border-gray-200 dark:border-gray-700">
                                    <label className="block text-xs font-bold text-gray-500 dark:text-gray-400 uppercase mb-1">{key}</label>
                                    <input
                                        type="number"
                                        value={value}
                                        onChange={(e) => setStats({ ...stats, [key]: parseInt(e.target.value) || 10 })}
                                        className="w-full text-center bg-transparent font-bold text-xl text-gray-900 dark:text-white focus:outline-none"
                                        min="1"
                                        max="30"
                                    />
                                </div>
                            ))}
                        </div>
                    </div>

                    {/* Inventory & Spells */}
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
                        <div className="space-y-2">
                            <label className="text-sm font-medium text-gray-700 dark:text-gray-300 flex items-center gap-2">
                                <Backpack size={16} />
                                Inventory
                            </label>
                            <textarea
                                value={inventory}
                                onChange={(e) => setInventory(e.target.value)}
                                className="w-full h-32 p-3 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500 resize-none"
                                placeholder="Sword, Shield, Potions..."
                            />
                        </div>
                        <div className="space-y-2">
                            <label className="text-sm font-medium text-gray-700 dark:text-gray-300 flex items-center gap-2">
                                <Sparkles size={16} />
                                Spells & Abilities
                            </label>
                            <textarea
                                value={spells}
                                onChange={(e) => setSpells(e.target.value)}
                                className="w-full h-32 p-3 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500 resize-none"
                                placeholder="Fireball, Magic Missile, Sneak Attack..."
                            />
                        </div>
                    </div>

                    {/* Notes */}
                    <div className="space-y-2">
                        <label className="text-sm font-medium text-gray-700 dark:text-gray-300">Notes & Backstory</label>
                        <textarea
                            value={notes}
                            onChange={(e) => setNotes(e.target.value)}
                            className="w-full h-24 p-3 rounded-lg border border-gray-300 dark:border-gray-600 bg-white dark:bg-gray-800 text-gray-900 dark:text-white focus:ring-2 focus:ring-purple-500 resize-none"
                            placeholder="Character backstory, quest notes..."
                        />
                    </div>
                </div>

                {/* Footer */}
                <div className="p-4 border-t border-gray-200 dark:border-gray-800 bg-gray-50 dark:bg-gray-800/50 flex justify-end gap-3">
                    <button
                        onClick={onClose}
                        className="px-4 py-2 text-gray-600 dark:text-gray-300 hover:bg-gray-200 dark:hover:bg-gray-700 rounded-lg transition-colors"
                    >
                        Cancel
                    </button>
                    <button
                        onClick={handleSave}
                        className="px-6 py-2 bg-blue-600 hover:bg-blue-700 text-white rounded-lg font-medium flex items-center gap-2 shadow-md hover:shadow-lg transition-colors"
                    >
                        <Save size={18} />
                        Save Character
                    </button>
                </div>
            </div>
        </motion.div>
    );
};
