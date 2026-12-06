import { Form } from '@inertiajs/react';

/** `name` is the shared APP_NAME. */
export default function Login({ name }: { name: string }) {
    return (
        <div className="flex min-h-screen items-center justify-center p-4">
            <div className="card w-full max-w-sm space-y-6 p-8">
                <h1 className="text-2xl">{name}</h1>

                <Form action="/login" method="post">
                    {({ errors, processing }) => (
                        <div className="space-y-4">
                            <div>
                                <label htmlFor="email" className="label">
                                    Email
                                </label>
                                <input
                                    id="email"
                                    name="email"
                                    type="email"
                                    autoComplete="email"
                                    autoFocus
                                    className="field"
                                />
                                {errors.email && <p className="error mt-1">{errors.email}</p>}
                            </div>

                            <div>
                                <label htmlFor="password" className="label">
                                    Password
                                </label>
                                <input
                                    id="password"
                                    name="password"
                                    type="password"
                                    autoComplete="current-password"
                                    className="field"
                                />
                                {errors.password && <p className="error mt-1">{errors.password}</p>}
                            </div>

                            <button type="submit" disabled={processing} className="btn btn-primary w-full">
                                Sign in
                            </button>
                        </div>
                    )}
                </Form>
            </div>
        </div>
    );
}
