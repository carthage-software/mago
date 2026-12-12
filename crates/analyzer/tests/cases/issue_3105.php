<?php

declare(strict_types=1);

function issue_3105_no_file_chosen(): bool
{
    if (!isset($_FILES['avatar'])) {
        return false;
    }

    return $_FILES['avatar']['error'] === UPLOAD_ERR_NO_FILE && $_FILES['avatar']['name'] === '';
}

function issue_3105_bracketed_field_error(): int
{
    if (!isset($_FILES['profile'])) {
        return -1;
    }

    $errors = $_FILES['profile']['error'];
    if (!is_array($errors)) {
        return $errors;
    }

    $error = $errors['avatar'] ?? -1;

    return is_int($error) ? $error : -1;
}

function issue_3105_nested_field_error(): int
{
    if (!isset($_FILES['rows'])) {
        return -1;
    }

    $errors = $_FILES['rows']['error'];
    if (!is_array($errors) || !is_array($errors[0] ?? null) || !is_int($errors[0]['photo'] ?? null)) {
        return -1;
    }

    return $errors[0]['photo'];
}

/**
 * @return array{string, string, string, int<0, 8>, int<0, max>}
 */
function issue_3105_single_file(): array
{
    if (!isset($_FILES['upload'])) {
        return ['', '', '', 4, 0];
    }

    $file = $_FILES['upload'];
    if (!is_string($file['name']) || !is_string($file['type']) || !is_string($file['tmp_name']) || !is_int($file['error']) || !is_int($file['size'])) {
        return ['', '', '', 4, 0];
    }

    return [$file['name'], $file['type'], $file['tmp_name'], $file['error'], $file['size']];
}
