<?php

declare(strict_types=1);

function finally_after_a_switch_break(int $value): string
{
    $result = '';
    switch ($value) {
        default:
            $text = 1;
            try {
                $text = 'a';
                break;
            } finally {
                $result = $text;
            }
    }

    return $result;
}

function finally_after_two_jumps(): void
{
    $result = null;
    while (rand(0, 1) === 1) {
        $text = 1;
        try {
            if (rand(0, 1) === 1) {
                $text = 'a';
                break;
            }

            if (rand(0, 1) === 1) {
                $text = 1.5;
                continue;
            }

            $text = true;
        } finally {
            $result = $text;
            \Mago\confirm($result, 'float(1.5)|int(1)|string(\'a\')|true');
        }

        \Mago\confirm($result, 'true');
    }

    \Mago\confirm($result, 'float(1.5)|null|string(\'a\')|true');
}

function finally_around_a_finally(): void
{
    $result = null;
    while (true) {
        $text = 1;
        try {
            try {
                $text = 'a';
                break;
            } finally {
                $text = [$text];
            }
        } finally {
            $result = $text;
        }
    }

    \Mago\confirm($result, 'list{string(\'a\')}');
}
