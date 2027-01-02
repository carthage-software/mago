<?php

declare(strict_types=1);

/** @return list<string> */
function output_of(string $command): array
{
    $output = '';
    $code = false;
    exec($command, $output, $code);
    if ($code > 0) {
        return [];
    }

    return $output;
}

/**
 * @param list<string> $lines
 *
 * @return list<string>
 */
function add_output(string $command, array $lines): array
{
    exec($command, $lines);

    return $lines;
}
