import Foundation
import OpenSimeShared
import Security

private struct Credentials: Codable {
    let username: String
    let password: String
    let student: Bool
}

private let origin = "https://agenda.sime.md"

private func portalURL(_ value: String) -> URL? {
    guard value.hasPrefix(origin + "/ords/"), !value.contains("\\"),
          let url = URL(string: value),
          url.scheme == "https", url.host == "agenda.sime.md", url.port == nil,
          url.password == nil, url.user == nil, url.standardized.path.hasPrefix("/ords/")
    else { return nil }
    return url
}

private final class RedirectPolicy: NSObject, URLSessionTaskDelegate {
    private var remaining = 5

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        // A login submission returns JSON. Never replay the form on a redirect.
        guard task.originalRequest?.httpMethod == "GET", request.httpMethod == "GET",
              remaining > 0, let destination = request.url,
              portalURL(destination.absoluteString) != nil
        else { completionHandler(nil); return }
        remaining -= 1
        completionHandler(request)
    }
}

final class PortalServices: AppleServices {
    private var session: URLSession?
    private let key: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: (Bundle.main.bundleIdentifier ?? "md.sime.opensime.preview") + ".portal",
        kSecAttrAccount as String: "remembered-account",
        kSecAttrSynchronizable as String: false
    ]

    func loadAccount() -> StoredAccount? {
        var query = key
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data,
              let decoded = try? JSONDecoder().decode(Credentials.self, from: data)
        else { return nil }
        return StoredAccount(username: decoded.username, password: decoded.password, student: decoded.student)
    }

    func saveAccount(account: StoredAccount) -> Bool {
        let value = Credentials(username: account.username, password: account.password, student: account.student)
        guard let data = try? JSONEncoder().encode(value) else { return false }
        var item = key
        item[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        item[kSecValueData as String] = data
        return SecItemAdd(item as CFDictionary, nil) == errSecSuccess
    }

    func clearAccount() -> Bool {
        let status = SecItemDelete(key as CFDictionary)
        return status == errSecSuccess || status == errSecItemNotFound
    }

    func resetSession() {
        session?.invalidateAndCancel()
        session = nil
    }

    func request(url: String, form: String?, referer: String?, result: PortalResult) {
        guard let target = portalURL(url) else { result.finish(status: 0, body: nil); return }
        var request = URLRequest(url: target, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 30)
        if let form {
            guard let referer, portalURL(referer) != nil,
                  ["/ords/wwv_flow.accept", "/ords/wwv_flow.ajax"].contains(target.path)
            else { result.finish(status: 0, body: nil); return }
            request.httpMethod = "POST"
            request.httpBody = Data(form.utf8)
            request.setValue("application/x-www-form-urlencoded; charset=UTF-8", forHTTPHeaderField: "Content-Type")
            request.setValue(origin, forHTTPHeaderField: "Origin")
            request.setValue(referer, forHTTPHeaderField: "Referer")
            request.setValue("XMLHttpRequest", forHTTPHeaderField: "X-Requested-With")
            let accept = form.contains("p_request=PLUGIN") ? "text/html, */*; q=0.01" :
                "application/json, text/javascript, */*; q=0.01"
            request.setValue(accept, forHTTPHeaderField: "Accept")
        }
        if session == nil {
            let config = URLSessionConfiguration.ephemeral
            config.urlCache = nil
            config.urlCredentialStorage = nil
            config.timeoutIntervalForResource = 30
            session = URLSession(configuration: config)
        }
        guard let session else { result.finish(status: 0, body: nil); return }
        Task { @MainActor in
            do {
                let (bytes, response) = try await session.bytes(for: request, delegate: RedirectPolicy())
                guard let http = response as? HTTPURLResponse else { throw URLError(.badServerResponse) }
                guard (200..<300).contains(http.statusCode) else {
                    bytes.task.cancel()
                    result.finish(status: Int32(http.statusCode), body: nil)
                    return
                }
                let limit = 8 * 1024 * 1024
                var data = Data()
                for try await byte in bytes {
                    guard data.count < limit else {
                        bytes.task.cancel()
                        throw URLError(.dataLengthExceedsMaximum)
                    }
                    data.append(byte)
                }
                result.finish(status: Int32(http.statusCode), body: String(data: data, encoding: .utf8))
            } catch {
                result.finish(status: 0, body: nil)
            }
        }
    }

    deinit { session?.invalidateAndCancel() }
}
