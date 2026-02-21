import React, { useState } from 'react';
import { Dices, X } from 'lucide-react';
import { motion } from 'framer-motion';
import { cn } from '../utils';

interface DiceRollerProps {
    onRoll: (result: string) => void;
    onClose: () => void;
}

type DieType = 'd4' | 'd6' | 'd8' | 'd10' | 'd12' | 'd20';

const DICE: { type: DieType; label: string; max: number; color: string }[] = [
    { type: 'd4', label: 'D4', max: 4, color: 'bg-red-500' },
    { type: 'd6', label: 'D6', max: 6, color: 'bg-blue-500' },
    { type: 'd8', label: 'D8', max: 8, color: 'bg-green-500' },
    { type: 'd10', label: 'D10', max: 10, color: 'bg-purple-500' },
    { type: 'd12', label: 'D12', max: 12, color: 'bg-orange-500' },
    { type: 'd20', label: 'D20', max: 20, color: 'bg-yellow-500' },
];

export const DiceRoller: React.FC<DiceRollerProps> = ({ onRoll, onClose }) => {
    const [rolling, setRolling] = useState<DieType | null>(null);
    const [result, setResult] = useState<{ type: DieType; value: number } | null>(null);

    const handleRoll = (die: typeof DICE[0]) => {
        setRolling(die.type);
        setResult(null);

        // Simulate rolling animation time
        setTimeout(() => {
            const value = Math.floor(Math.random() * die.max) + 1;
            setResult({ type: die.type, value });
            setRolling(null);

            // Auto-send after a brief pause to let user see the result
            setTimeout(() => {
                onRoll(`🎲 Rolled a ${die.label}: **${value}**`);
            }, 1000);
        }, 600);
    };

    return (
        <motion.div
            initial={{ opacity: 0, scale: 0.9 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.9 }}
            className="absolute bottom-20 right-4 w-64 bg-white dark:bg-gray-800 rounded-xl shadow-2xl border border-gray-200 dark:border-gray-700 overflow-hidden z-50"
        >
            <div className="p-3 bg-gray-50 dark:bg-gray-900 border-b border-gray-200 dark:border-gray-700 flex items-center justify-between flex-row-reverse">
                <h3 className="font-semibold text-gray-700 dark:text-gray-200 flex items-center gap-2">
                    <Dices size={18} />
                    Dice Roller
                </h3>
                <button
                    onClick={onClose}
                    className="text-gray-400 hover:text-gray-600 dark:hover:text-gray-200 transition-colors"
                >
                    <X size={16} />
                </button>
            </div>

            <div className="p-4 grid grid-cols-3 gap-3">
                {DICE.map((die) => (
                    <button
                        key={die.type}
                        onClick={() => handleRoll(die)}
                        disabled={rolling !== null}
                        className={cn(
                            "flex flex-col items-center justify-center p-2 rounded-lg transition-all",
                            "hover:bg-gray-100 dark:hover:bg-gray-700 active:scale-95",
                            rolling === die.type && "animate-pulse",
                            result?.type === die.type && "ring-2 ring-offset-1 ring-blue-500 dark:ring-offset-gray-800"
                        )}
                    >
                        <div className={cn(
                            "w-10 h-10 rounded-lg flex items-center justify-center text-white font-bold shadow-sm mb-1",
                            die.color,
                            rolling === die.type && "animate-spin"
                        )}>
                            {result?.type === die.type ? result.value : die.label}
                        </div>
                        <span className="text-xs text-gray-500 dark:text-gray-400">{die.type}</span>
                    </button>
                ))}
            </div>

            {result && (
                <div className="p-3 bg-blue-50 dark:bg-blue-900/20 text-center border-t border-blue-100 dark:border-blue-800">
                    <span className="text-sm text-blue-800 dark:text-blue-200">
                        Rolled {result.type.toUpperCase()}: <span className="font-bold text-lg">{result.value}</span>
                    </span>
                </div>
            )}
        </motion.div>
    );
};
