<?php

declare(strict_types=1);

enum Suit
{
    case Hearts;
    case Spades;
}

/** @param list<int> $list */
function first_set(?DateTime $date, ?Suit $suit, array $list): string
{
    switch (true) {
        case $date:
            return 'date';
        case $suit:
            return 'suit';
        case $list:
            return 'list';
        default:
            return 'none';
    }
}

/** @param list<int> $list */
function first_empty(?DateTime $date, array $list): string
{
    switch (false) {
        case $date:
            return 'date';
        case $list:
            return 'list';
        default:
            return 'none';
    }
}

function object_subject(?DateTime $date, bool $flag): string
{
    switch ($date) {
        case $flag:
            return 'same';
        default:
            return 'other';
    }
}

function never_false(DateTime $date): string
{
    switch (false) {
        // @mago-expect analysis:never-matching-switch-case
        case $date:
            return 'date';
        default:
            return 'none';
    }
}
