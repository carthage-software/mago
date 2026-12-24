<?php

declare(strict_types=1);

function switch_true_with_always_matching_last_case(int $number): string
{
    switch (true) {
        case $number < 0:
            return 'negative';
        // @mago-expect analysis:redundant-comparison
        // @mago-expect analysis:redundant-condition
        case $number >= 0:
            return 'non-negative';
    }
}

function switch_true_without_always_matching_case(int $number): string
{
    switch (true) {
        case $number < 0:
            return 'negative';
        case $number > 0:
            return 'positive';
    }

    return 'zero';
}
