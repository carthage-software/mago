<?php

declare(strict_types=1);

function preg_split_offsets(string $subject): int
{
    $parts = preg_split('/,/', $subject, -1, PREG_SPLIT_OFFSET_CAPTURE);
    if ($parts === false) {
        return 0;
    }

    $total = 0;
    foreach ($parts as [$text, $offset]) {
        $total += strlen($text) + $offset;
    }

    return $total;
}
