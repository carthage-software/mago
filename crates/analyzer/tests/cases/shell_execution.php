<?php

declare(strict_types=1);

function shell_execution_statement(): void
{
    `touch foo`;
}

/**
 * @pure
 */
function shell_execution_in_pure_function(): string
{
    // @mago-expect analysis:impure-construct
    return (string) `ls`;
}

function shell_execution_result(): string
{
    $output = `ls`;
    if ($output === false || $output === null) {
        return '';
    }

    return $output;
}

function shell_execution_comparison(): bool
{
    return `ls` === 'a';
}
