<?php

declare(strict_types=1);

/**
 * @throws RuntimeException
 */
function try_overwritten_values_may_throw(): void
{
    throw new RuntimeException();
}

/**
 * @throws RuntimeException
 */
function try_overwritten_item_reaches_finally(): void
{
    $state = [];
    try {
        $state['status'] = 'download';
        try_overwritten_values_may_throw();
        $state['status'] = 'done';
    } finally {
        if (isset($state['status']) && $state['status'] === 'download') {
            echo 'failed';
        }
    }
}

/**
 * @throws RuntimeException
 */
function try_overwritten_variable_reaches_finally(): void
{
    $status = 'start';
    try {
        $status = 'download';
        try_overwritten_values_may_throw();
        $status = 'done';
    } finally {
        if ($status === 'download') {
            echo 'failed';
        }
    }
}

function try_overwritten_values_reach_catch(): void
{
    $status = 'start';
    $state = [];
    try {
        $status = 'download';
        $state['status'] = 'download';
        try_overwritten_values_may_throw();
        $status = 'done';
        $state['status'] = 'done';
    } catch (RuntimeException) {
        if ($status === 'download' || ($state['status'] ?? null) === 'download') {
            echo 'failed';
        }
    }
}

/**
 * @throws RuntimeException
 */
function try_overwritten_values_defined_in_try_stay_defined(bool $placeholder): string
{
    try {
        $path = null;
        $path = $placeholder ? 'placeholder' : 'path';
        try_overwritten_values_may_throw();

        return $path;
    } finally {
        echo (string) $path;
    }
}

function try_overwritten_values_takes_int(int $status): void
{
    echo $status;
}

/**
 * @param callable(): (int|string) $work
 */
function try_overwritten_values_pass_through_catch(callable $work): void
{
    $status = 0;
    try {
        $status = $work();
        $status = is_int($status) ? $status : 0;
    } catch (Throwable) {
        $status = 1;
    } finally {
        try_overwritten_values_takes_int($status);
    }
}
