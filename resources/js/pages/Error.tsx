interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-screen items-center justify-center px-6">
            <main className="card flex items-center gap-4 px-6 py-4">
                <h1 className="border-r-2 border-ink pr-4 text-2xl">{error.status}</h1>
                <p className="text-sm">{error.message}</p>
            </main>
        </div>
    );
}
