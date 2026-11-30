<?php
declare(strict_types=1);

/**
 * Space Universal `@server` Runtime (Standalone Single File — SML v1.1)
 *
 * Drop this file + `.htaccess` + any `.space` file into `public_html/` on any
 * standard cPanel / Apache / LiteSpeed PHP host.
 *
 * - Static `.space` files (without `@server`) stream straight through untouched.
 * - Dynamic `.space` files (with `@server { ... }`) execute parameterized `query`
 *   and `action` SQL blocks against SQLite (zero setup!) or optional MySQL (`db_config.php`),
 *   expand `sql_repeat (from: "...")`, strip `@server` completely, and stream pure `text/space`!
 */

header('Content-Type: text/space; charset=UTF-8');

$reqFile = trim((string)($_GET['file'] ?? 'index.space'));
$reqFile = str_replace(['..', "\0"], '', ltrim($reqFile, '/'));
if (!preg_match('/\.(space|sml)$/i', $reqFile)) {
    http_response_code(400);
    echo "space \"Error\" { panel \"Invalid File\" { p { \"Only .space / .sml files are supported.\" } } }\n";
    exit;
}

$fullPath = __DIR__ . '/' . $reqFile;
if (!is_file($fullPath)) {
    http_response_code(404);
    echo "space \"404 Not Found\" { panel \"Page Not Found\" { p { \"File not found.\" } } }\n";
    exit;
}

$source = (string)file_get_contents($fullPath);

// Fast path: static `.space` file with no `@server {` directive
if (preg_match('/^[ \t]*@server[ \t]*\{/m', $source, $srvMatch, PREG_OFFSET_CAPTURE) !== 1) {
    echo $source;
    exit;
}

function sp_find_matching_brace(string $src, int $openIdx): ?int
{
    $len = strlen($src);
    $depth = 0;
    $inStr = null;
    for ($i = $openIdx; $i < $len; $i++) {
        $ch = $src[$i];
        if ($inStr !== null) {
            if ($ch === '\\' && $i + 1 < $len) {
                $i++;
                continue;
            }
            if ($ch === $inStr) {
                $inStr = null;
            }
            continue;
        }
        if ($ch === '/' && $i + 1 < $len && $src[$i + 1] === '/') {
            $nl = strpos($src, "\n", $i);
            $i = ($nl === false) ? $len : $nl;
            continue;
        }
        if ($ch === '"' || $ch === "'") {
            $inStr = $ch;
            continue;
        }
        if ($ch === '{') {
            $depth++;
        } elseif ($ch === '}') {
            $depth--;
            if ($depth === 0) {
                return $i;
            }
        }
    }
    return null;
}

function sp_unquote(string $s): string
{
    $t = trim($s);
    if ((strlen($t) >= 2) && (($t[0] === '"' && $t[strlen($t) - 1] === '"') || ($t[0] === "'" && $t[strlen($t) - 1] === "'"))) {
        return str_replace(['\\"', '\\n'], ['"', "\n"], substr($t, 1, -1));
    }
    return $t;
}

function sp_sml_esc(string $s): string
{
    $s = str_replace(["\r\n", "\r"], "\n", $s);
    return str_replace(['\\', '"', "\n"], ['\\\\', '\\"', '\\n'], $s);
}

$srvPos = (int)$srvMatch[0][1];
$openIdx = $srvPos + strlen($srvMatch[0][0]) - 1;
$closeIdx = sp_find_matching_brace($source, $openIdx);
if ($closeIdx === null) {
    echo $source;
    exit;
}

$srvBody = substr($source, $openIdx + 1, $closeIdx - $openIdx - 1);
$clientSml = substr($source, 0, $srvPos) . substr($source, $closeIdx + 1);

// Parse `@server` properties (`db:`, `init_sql:`, `admin_secret:`) and nested `query` / `action` blocks
$dbTarget = 'my_space.sqlite';
$adminSecret = '';
$initSqlList = [];
$queries = [];
$actions = [];

$pos = 0;
$bLen = strlen($srvBody);
while ($pos < $bLen) {
    while ($pos < $bLen && ctype_space($srvBody[$pos])) {
        $pos++;
    }
    if ($pos >= $bLen) {
        break;
    }
    if (substr($srvBody, $pos, 2) === '//') {
        $nl = strpos($srvBody, "\n", $pos);
        $pos = ($nl === false) ? $bLen : $nl + 1;
        continue;
    }

    $isQ = substr($srvBody, $pos, 5) === 'query';
    $isA = substr($srvBody, $pos, 6) === 'action';
    if ($isQ || $isA) {
        $kwLen = $isQ ? 5 : 6;
        $subOpenRel = strpos(substr($srvBody, $pos + $kwLen), '{');
        if ($subOpenRel !== false) {
            $hdr = trim(substr($srvBody, $pos + $kwLen, $subOpenRel));
            $subOpen = $pos + $kwLen + $subOpenRel;
            $subClose = sp_find_matching_brace($srvBody, $subOpen);
            if ($subClose !== null) {
                $name = sp_unquote(explode('(', $hdr, 2)[0]);
                $subBody = substr($srvBody, $subOpen + 1, $subClose - $subOpen - 1);
                $sql = '';
                $defaults = [];
                foreach (explode("\n", $subBody) as $line) {
                    $l = trim($line);
                    if ($l === '' || strpos($l, '//') === 0) {
                        continue;
                    }
                    $colon = strpos($l, ':');
                    if ($colon !== false) {
                        $k = trim(substr($l, 0, $colon));
                        $v = sp_unquote(substr($l, $colon + 1));
                        if ($k === 'sql') {
                            $sql = $v;
                        } elseif (strpos($k, 'default_') === 0) {
                            $defaults[substr($k, 8)] = $v;
                        }
                    }
                }
                if ($name !== '' && $sql !== '') {
                    if ($isQ) {
                        $queries[$name] = ['sql' => $sql, 'defaults' => $defaults];
                    } else {
                        $actions[$name] = [
                            'sql'          => $sql,
                            'require_auth' => strpos($hdr, 'require_auth: true') !== false,
                        ];
                    }
                }
                $pos = $subClose + 1;
                continue;
            }
        }
    }

    $nl = strpos($srvBody, "\n", $pos);
    $lineEnd = ($nl === false) ? $bLen : $nl;
    $line = trim(substr($srvBody, $pos, $lineEnd - $pos));
    $colon = strpos($line, ':');
    if ($colon !== false) {
        $k = trim(substr($line, 0, $colon));
        $v = sp_unquote(substr($line, $colon + 1));
        if ($k === 'db' || $k === 'database') {
            $dbTarget = $v;
        } elseif ($k === 'admin_secret') {
            $adminSecret = $v;
        } elseif ($k === 'init_sql') {
            $initSqlList[] = $v;
        }
    }
    $pos = $lineEnd + 1;
}

// Open database: optional `db_config.php` for MySQL, otherwise zero-config local SQLite!
$pdo = null;
try {
    if ($dbTarget === 'mysql' && is_file(__DIR__ . '/db_config.php')) {
        $cfg = require __DIR__ . '/db_config.php';
        $dsn = sprintf('mysql:host=%s;dbname=%s;charset=utf8mb4', $cfg['host'] ?? 'localhost', $cfg['dbname'] ?? '');
        $pdo = new PDO($dsn, (string)($cfg['username'] ?? ''), (string)($cfg['password'] ?? ''), [
            PDO::ATTR_ERRMODE            => PDO::ERRMODE_EXCEPTION,
            PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
        ]);
    } else {
        $safeDb = str_replace(['..', "\0"], '', ltrim($dbTarget, '/'));
        $dbFile = __DIR__ . '/' . ($safeDb !== '' ? $safeDb : 'my_space.sqlite');
        $dir = dirname($dbFile);
        if (!is_dir($dir)) {
            @mkdir($dir, 0775, true);
        }
        $pdo = new PDO('sqlite:' . $dbFile, null, null, [
            PDO::ATTR_ERRMODE            => PDO::ERRMODE_EXCEPTION,
            PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
        ]);
    }
} catch (Throwable $e) {
    $pdo = null;
}

$params = array_merge($_GET, $_POST);
$notice = '';
$errorMsg = '';

if ($pdo !== null) {
    foreach ($initSqlList as $initSql) {
        try {
            $pdo->exec($initSql);
        } catch (Throwable $e) {
            // Ignore already-initialized or read-only errors
        }
    }

    $runPrepared = static function (PDO $pdo, string $sql, array $params, array $defaults = []): array {
        $bind = [];
        if (preg_match_all('/:([a-zA-Z_][a-zA-Z0-9_]*)/', $sql, $m)) {
            foreach (array_unique($m[1]) as $pName) {
                $val = isset($params[$pName]) && trim((string)$params[$pName]) !== ''
                    ? (string)$params[$pName]
                    : (string)($defaults[$pName] ?? '');
                $bind[$pName] = $val;
            }
        }
        $stmt = $pdo->prepare($sql);
        $stmt->execute($bind);
        return $stmt->fetchAll(PDO::FETCH_ASSOC);
    };

    $actName = trim((string)($params['space_action'] ?? ''));
    if ($actName !== '' && isset($actions[$actName])) {
        $act = $actions[$actName];
        $authOk = !$act['require_auth']
            || ($adminSecret !== '' && hash_equals($adminSecret, (string)($params['admin_pass'] ?? '')));
        if (!$authOk) {
            $errorMsg = 'Invalid admin password.';
        } else {
            try {
                $runPrepared($pdo, $act['sql'], $params);
                $notice = 'Saved successfully!';
            } catch (Throwable $e) {
                $errorMsg = 'Save error: ' . $e->getMessage();
            }
        }
    }

    $datasets = [];
    foreach ($queries as $qName => $qDef) {
        try {
            $datasets[$qName] = $runPrepared($pdo, $qDef['sql'], $params, $qDef['defaults']);
        } catch (Throwable $e) {
            $datasets[$qName] = [];
        }
    }

    while (($rPos = strpos($clientSml, 'sql_repeat')) !== false) {
        $rest = substr($clientSml, $rPos);
        $openRel = strpos($rest, '{');
        if ($openRel === false) {
            break;
        }
        $hdr = substr($rest, 0, $openRel);
        if (preg_match('/from\s*:\s*["\']?([a-zA-Z0-9_-]+)["\']?/', $hdr, $fm) !== 1) {
            break;
        }
        $qName = $fm[1];
        $openIdx2 = $rPos + $openRel;
        $closeIdx2 = sp_find_matching_brace($clientSml, $openIdx2);
        if ($closeIdx2 === null) {
            break;
        }
        $tmpl = substr($clientSml, $openIdx2 + 1, $closeIdx2 - $openIdx2 - 1);
        $expanded = '';
        foreach ($datasets[$qName] ?? [] as $row) {
            $chunk = $tmpl;
            foreach ($row as $col => $val) {
                $chunk = str_replace('{{' . $col . '}}', sp_sml_esc((string)($val ?? '')), $chunk);
            }
            $expanded .= $chunk . "\n";
        }
        $clientSml = substr($clientSml, 0, $rPos) . $expanded . substr($clientSml, $closeIdx2 + 1);
    }
}

$clientSml = str_replace(
    ['{{@server.notice}}', '{{@server.error}}'],
    [sp_sml_esc($notice), sp_sml_esc($errorMsg)],
    $clientSml
);

echo $clientSml;
