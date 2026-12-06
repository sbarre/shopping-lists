import { Link } from '@inertiajs/react';

interface Tag {
    id: number;
    name: string;
}

interface Props {
    legend: 'Groups' | 'Stores';
    options: Tag[];
    chosen: number[];
    onChange: (chosen: number[]) => void;
}

/** Which groups or stores a list offers, chosen from all of them. */
export default function TagChoices({ legend, options, chosen, onChange }: Props) {
    return (
        <fieldset>
            <legend className="label mb-2">{legend}</legend>

            {options.length === 0 ? (
                <p className="text-sm text-bark">
                    No {legend.toLowerCase()} yet.{' '}
                    <Link href="/settings" className="link">
                        Add some in Settings
                    </Link>
                </p>
            ) : (
                <div className="flex flex-wrap gap-x-4 gap-y-2">
                    {options.map((option) => (
                        <label key={option.id} className="flex items-center gap-2 text-sm">
                            <input
                                type="checkbox"
                                checked={chosen.includes(option.id)}
                                onChange={(event) =>
                                    onChange(
                                        event.target.checked
                                            ? [...chosen, option.id]
                                            : chosen.filter((id) => id !== option.id),
                                    )
                                }
                            />
                            {option.name}
                        </label>
                    ))}
                </div>
            )}
        </fieldset>
    );
}
