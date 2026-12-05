<?php

declare(strict_types=1);

/**
 * @param list<mixed> $rows
 *
 * @return list<string>
 */
function parameter_docblock_var_emails(array $rows): array
{
    return array_map(static fn(/** @var array{email: string} */ array $row): string => $row['email'], $rows);
}

/**
 * @param list<mixed> $rows
 *
 * @return list<string>
 */
function parameter_docblock_var_closure(array $rows): array
{
    return array_map(static function (/** @var array{email: string} */ array $row): string {
        return $row['email'];
    }, $rows);
}

function parameter_docblock_var_text(bool $loud, /** @var non-empty-string */ string $text): string
{
    return $loud ? strtoupper($text) : $text;
}

/**
 * @template T
 *
 * @return T
 */
function parameter_docblock_var_identity(/** @var T */ mixed $value): mixed
{
    return $value;
}

function parameter_docblock_var_takes_string(string $value): string
{
    return $value;
}

function parameter_docblock_var_default(/** @var non-empty-string */ $text = null): string
{
    return $text ?? 'none';
}

/**
 * @param int $value
 */
function parameter_docblock_var_param_wins(/** @var string */ $value): int
{
    return $value;
}

function parameter_docblock_var_plain(/** not a type */ int $value): int
{
    return $value;
}

function parameter_docblock_var_named(/** @var non-empty-string $text */ string $text): string
{
    return $text;
}

function parameter_docblock_var_other_name(/** @var non-empty-string $rule */ string $text): string
{
    return $text;
}

/** @mago-expect analysis:invalid-argument */
parameter_docblock_var_text(true, '');
/** @mago-expect analysis:invalid-argument */
parameter_docblock_var_takes_string(parameter_docblock_var_identity(1));
parameter_docblock_var_default(null);
parameter_docblock_var_param_wins(1);
parameter_docblock_var_plain(1);
/** @mago-expect analysis:invalid-argument */
parameter_docblock_var_named('');
parameter_docblock_var_other_name('');
