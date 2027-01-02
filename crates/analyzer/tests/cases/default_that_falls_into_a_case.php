<?php

declare(strict_types=1);

function default_with_a_body(string $name): void
{
    switch ($name) {
        default:
            if ($name === 'other') {
                echo 'other';
            }
        case 'a':
            echo 'a or other';
            break;
        case 'b':
            echo 'b';
    }
}

function default_as_a_label(string $name): string
{
    switch ($name) {
        case 'b':
            return 'b';
        default:
        case 'a':
            return $name === 'other' ? 'other' : 'a or unknown';
    }
}

function case_after_the_group(string $name): string
{
    switch ($name) {
        default:
        case 'a':
            return 'a or other';
        case 'b':
            return $name;
    }
}
