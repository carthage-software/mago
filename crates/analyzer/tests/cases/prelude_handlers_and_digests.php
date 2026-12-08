<?php

declare(strict_types=1);

/** @return non-empty-string */
function mac(string $key): string
{
    return hash_hmac('sha256', 'data', $key);
}

/** @return non-empty-string */
function derive(string $password): string
{
    return hash_pbkdf2('sha256', $password, 'salt', 1000);
}

function install_handlers(): void
{
    set_error_handler(static function (int $level, string $message, string $file, int $line): bool {
        echo $level . $message . $file . $line;

        return true;
    });

    set_error_handler(
        // @mago-expect analysis:invalid-argument
        static fn (int $level, string $message, string $file, int $line, array $context): bool => true,
    );

    set_exception_handler(static function (Throwable $exception): void {
        echo $exception->getMessage();
    });
}

/** @param Iterator<string, int> $iterator */
function first_key(Iterator $iterator): string
{
    return $iterator->key();
}

function multiple(): void
{
    // @mago-expect analysis:possibly-invalid-argument
    echo first_key(new MultipleIterator());

    echo round(1.5);
}
