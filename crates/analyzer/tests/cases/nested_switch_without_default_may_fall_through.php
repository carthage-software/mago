<?php

declare(strict_types=1);

function switch_in_an_if(bool $flag, int $number): int
{
    if ($flag) {
        switch ($number) {
            case 1:
                return 1;
            case 2:
                return 2;
        }
    } else {
        return 3;
    }

    // @mago-expect analysis:invalid-return-statement
    return 'reached';
}

function switch_in_a_try(int $number): int
{
    try {
        switch ($number) {
            case 1:
                return 1;
            case 2:
                return 2;
        }
    } finally {
        echo 'a';
    }

    // @mago-expect analysis:invalid-return-statement
    return 'reached';
}

function switch_beside_an_assignment(bool $flag, int $number): void
{
    if ($flag) {
        switch ($number) {
            case 1:
                return;
            case 2:
                return;
        }
    } else {
        $text = 'a';
    }

    \Mago\confirm($text ?? null, 'null|string(\'a\')');
}

enum NestedSwitchSuit
{
    case Hearts;
    case Spades;
}

function complete_switch_in_an_if(bool $flag, NestedSwitchSuit $suit): int
{
    if ($flag) {
        switch ($suit) {
            case NestedSwitchSuit::Hearts:
                return 1;
            case NestedSwitchSuit::Spades:
                return 2;
        }
    } else {
        return 3;
    }
}
