<?php

declare(strict_types=1);

function issue_3106_uploaded_path(): string
{
    if (isset($_FILES['f']['tmp_name']) && is_string($_FILES['f']['tmp_name']) && is_uploaded_file($_FILES['f']['tmp_name'])) {
        return $_FILES['f']['tmp_name'];
    }

    return '';
}

function issue_3106_moved_path(): string
{
    if (isset($_FILES['f']['tmp_name']) && is_string($_FILES['f']['tmp_name'])) {
        move_uploaded_file($_FILES['f']['tmp_name'], '/tmp/upload');
        error_log('moved');

        return $_FILES['f']['tmp_name'];
    }

    return '';
}

function issue_3106_session_start(): string
{
    if (isset($_SESSION['user']) && is_string($_SESSION['user'])) {
        session_start();

        // @mago-expect analysis:mixed-return-statement,possibly-undefined-string-array-index
        return $_SESSION['user'];
    }

    return '';
}

function issue_3106_user_code(): void
{
    $_GET['page'] = 'home';
}

function issue_3106_user_function(): string
{
    if (isset($_GET['page']) && is_string($_GET['page'])) {
        issue_3106_user_code();

        // @mago-expect analysis:invalid-return-statement,possibly-undefined-string-array-index
        return $_GET['page'];
    }

    return '';
}

function issue_3106_callback(): string
{
    if (isset($_GET['page']) && is_string($_GET['page'])) {
        array_map(issue_3106_user_code(...), [1]);

        // @mago-expect analysis:invalid-return-statement,possibly-undefined-string-array-index
        return $_GET['page'];
    }

    return '';
}
