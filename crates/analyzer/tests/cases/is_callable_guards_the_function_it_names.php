<?php

declare(strict_types=1);

function is_callable_guards_the_function_it_names(): void
{
    if (!is_callable('is_callable_guards_the_function_it_names_missing')) {
        return;
    }

    is_callable_guards_the_function_it_names_missing();
}

function is_callable_guards_the_function_it_names_in_branch(): void
{
    if (is_callable('is_callable_guards_the_function_it_names_other')) {
        is_callable_guards_the_function_it_names_other();
    }

    // @mago-expect analysis:non-existent-function
    is_callable_guards_the_function_it_names_other();
}

function is_callable_does_not_guard_another_function(): void
{
    if (is_callable('is_callable_guards_the_function_it_names_other')) {
        // @mago-expect analysis:non-existent-function
        is_callable_guards_the_function_it_names_unknown();
    }
}
