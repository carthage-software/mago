<?php

declare(strict_types=1);

final class Box
{
    public float $width = 1.0;

    public bool $open = true;
}

function early_return(?DateTime $date, Box $box, bool $a, bool $b): void
{
    $both = $date === null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);
    if ($both) {
        return;
    }

    if ($date !== null) {
        echo $date->format('c');
    }
}

function true_branch(?DateTime $date, Box $box, bool $a, bool $b): string
{
    $set = $date !== null && ($a || $b ? $box->width > 0 || $box->open : $box->width > 0);

    return $set ? $date->format('c') : 'none';
}
