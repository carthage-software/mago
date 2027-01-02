<?php

declare(strict_types=1);

/** @param list<int> $numbers */
function last_label(array $numbers): ?string
{
    array_map(static function (int $number) use (&$label): int {
        $label = "number {$number}";

        return $number;
    }, $numbers);

    return $label;
}

/** @param list<int> $numbers */
function last_label_through_a_callable(array $numbers): ?string
{
    $map = array_map(...);
    $map(static function (int $number) use (&$label): int {
        $label = "number {$number}";

        return $number;
    }, $numbers);

    return $label;
}

/** @return list<string> */
function collect_words(string $text): array
{
    preg_replace_callback('/\w+/', static function (array $match) use (&$words): string {
        $words[] = implode('', $match);

        return '';
    }, $text);

    return $words ?? [];
}
